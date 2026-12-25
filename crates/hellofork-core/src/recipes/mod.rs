//! Recipes (ticket #9): the person's Agent writes each card's full Recipe in the background, the recipe page
//! scales it for 2/3/4/6 people ([`scale`]) and cook mode keeps the screen awake ([`awake`]).
//!
//! Writing a Recipe is a `recipe` Job: the card (title, time, calories, tags...) and the Plan (avoid-lists,
//! notes) go into `prompts/recipe.v5.txt`; the Agent answers one [`RecipeDraft`], validated against its JSON
//! Schema by the Agent runner (one retry with the error), then checked here for what a schema can't say
//! (steps point at real ingredients, amounts present, nothing from the avoid-lists). The allergens are the core's,
//! not the Agent's: [`crate::allergens::derive`] decides each ingredient's `contains` from its name and the
//! Recipe's `allergens` as their union (ticket #93). A draft that fails those checks gets one more run with the
//! problem named. The card's own fields win over the draft's, so the recipe page always matches the Menu card.
//! `recipe.get` answers `null` until the Recipe is saved.
//!
//! [`write_week`] writes a week's missing Recipes one after another, picked cards first (the Menu writer starts it
//! once a Menu's cards are in); [`start`] is `recipe.write` (one card, now, ahead of that queue). A Recipe
//! already being written is never written twice at once: the second call gets the running Job.

pub mod awake;
pub mod scale;
pub mod steps;
pub mod text;

pub use scale::{PEOPLE, scale_amount, scale_ingredient, scale_recipe};
pub use steps::scale_step_text;
pub use text::recipe_text;

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use serde::Serialize;

use crate::agent::prompts::{JSON_RETRY, Prompt};
use crate::agent::{AgentRunner, NO_TOOLS};
use crate::allergens::{mentions, wheat_claimed_away};
use crate::error::{CoreError, ErrorCode, Result};
use crate::store::{Store, now};
use crate::types::*;

/// The full-Recipe prompt (see `prompts/README.md`), registered in [`crate::agent::prompts`].
pub const RECIPE_PROMPT: Prompt = crate::agent::prompts::RECIPE;

/// The servings the Agent writes amounts for; the recipe page and the Box scale from it.
pub const BASE_SERVINGS: u8 = 2;

/// A Recipe's calories per serving as its Menu card shows them: its nutrition's energy, rounded; `None` when the
/// Agent gave none (zero or not a number). Once a Recipe is written its card takes this number
/// ([`Store::save_recipe`]), so the Menu card and the recipe page agree.
pub fn card_calories(nutrition: &Nutrition) -> Option<u32> {
    let kcal = nutrition.energy_kcal;
    (kcal.is_finite() && kcal >= 0.5).then(|| kcal.round().min(f64::from(u32::MAX)) as u32)
}

/// Job id → the Recipe id it writes, for every Recipe Job running in this process (any store: tests open
/// several). A Job left unfinished by a restart isn't here, so it never blocks a new write.
static IN_FLIGHT: LazyLock<Mutex<HashMap<String, RecipeId>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Removes a Job from [`IN_FLIGHT`] when its run ends, however it ends.
struct InFlight(String);

impl Drop for InFlight {
    fn drop(&mut self) {
        if let Ok(mut m) = IN_FLIGHT.lock() {
            m.remove(&self.0);
        }
    }
}

/// Everything one write needs, gathered before the Job starts.
struct Prepared {
    job: Job,
    agent: AgentKind,
    card: RecipeCard,
    plan: Option<Plan>,
    guard: InFlight,
}

/// `recipe.write`: starts writing this card's full Recipe in the background and returns its Job (or the Job
/// already writing it).
pub async fn start(store: &Store, runner: AgentRunner, id: &str) -> Result<Job> {
    match prepare(store, id).await? {
        Ok(p) => {
            let job = p.job.clone();
            let store = store.clone();
            tokio::spawn(async move {
                run(&store, &runner, p).await;
            });
            Ok(job)
        }
        Err(running) => Ok(running),
    }
}

/// Writes this card's Recipe now and returns the finished Job (done or failed).
pub async fn write_now(store: &Store, runner: &AgentRunner, id: &str) -> Result<Job> {
    match prepare(store, id).await? {
        Ok(p) => Ok(run(store, runner, p).await),
        Err(running) => Ok(running),
    }
}

/// Writes every Recipe a week's Menu is still missing (cards `card` or `failed`), one after another, picked
/// cards first. Returns the finished Jobs. Cards whose Recipe is already being written are skipped.
pub async fn write_week(store: &Store, runner: &AgentRunner, week: &str) -> Result<Vec<Job>> {
    let mut jobs = Vec::new();
    for id in queue(store, week).await? {
        // Picks can change while the queue runs; a card already written (or removed) is skipped.
        match store.card(week, &id).await? {
            Some(c) if matches!(c.recipe_status, RecipeStatus::Card | RecipeStatus::Failed) => {}
            _ => continue,
        }
        if let Ok(p) = prepare(store, &id).await? {
            jobs.push(run(store, runner, p).await);
        }
    }
    Ok(jobs)
}

/// Writes again the Recipes a restart cut off: [`write_week`] for each week a cut-off `recipe` job wrote for
/// (`jobs::cut_off_recipe_weeks`), picked cards first, one week after another. A week whose Menu ended failed
/// is skipped: its Menu waits for Try again, and nothing writes a whole Menu's Recipes unasked. Core starts it
/// in the background when it opens its store. Returns the finished Jobs.
pub async fn resume(store: &Store, runner: &AgentRunner, weeks: &[WeekId]) -> Result<Vec<Job>> {
    let mut jobs = Vec::new();
    for week in weeks {
        if store.menu(week).await?.status == MenuStatus::Failed {
            continue;
        }
        jobs.extend(write_week(store, runner, week).await?);
    }
    Ok(jobs)
}

/// The order [`write_week`] writes in: picked cards (in pick order), then the rest of the Menu.
pub async fn queue(store: &Store, week: &str) -> Result<Vec<RecipeId>> {
    let menu = store.menu(week).await?;
    let missing: HashSet<&str> = menu
        .cards
        .iter()
        .filter(|c| matches!(c.recipe_status, RecipeStatus::Card | RecipeStatus::Failed))
        .map(|c| c.id.as_str())
        .collect();
    let mut out: Vec<RecipeId> = menu
        .picks
        .iter()
        .filter(|id| missing.contains(id.as_str()))
        .cloned()
        .collect();
    for c in &menu.cards {
        if missing.contains(c.id.as_str()) && !out.contains(&c.id) {
            out.push(c.id.clone());
        }
    }
    Ok(out)
}

/// `Ok(prepared)` to write, or `Err(job)` when this Recipe is already being written.
async fn prepare(store: &Store, id: &str) -> Result<std::result::Result<Prepared, Job>> {
    let agent = store.settings().await?.agent.ok_or_else(|| {
        CoreError::new(
            ErrorCode::Invalid,
            "Pick your AI in Settings first: it writes the recipes.",
        )
    })?;
    // Ticket #122: a Cookbook card no Menu holds any more is written from the copy kept with its save.
    let (week, card) = match store.find_card(id).await? {
        Some((week, card)) => (Some(week), card),
        None => (
            None,
            store.saved_card(id).await?.ok_or_else(|| {
                CoreError::new(ErrorCode::NotFound, format!("no card {id} on any Menu"))
            })?,
        ),
    };
    let plan = store.plan().await?;

    let at = now();
    let job = Job {
        id: format!("j_recipe_{}", unique()),
        kind: JobKind::Recipe,
        status: JobStatus::Queued,
        step_label: format!("Writing {}", card.title),
        progress: None,
        week,
        recipe_id: Some(id.to_string()),
        order_id: None,
        source_url: None,
        question: None,
        error: None,
        created_at: at.clone(),
        updated_at: at,
    };
    // A Job of this store already writing this Recipe answers instead of a second run. The check and the claim
    // happen under one lock when no other Job holds the id (the app's case: one store per process).
    let lock = || {
        IN_FLIGHT
            .lock()
            .map_err(|_| CoreError::internal("recipe queue lock poisoned"))
    };
    let candidates: Vec<String> = {
        let mut m = lock()?;
        let c: Vec<String> = m
            .iter()
            .filter(|(_, r)| r.as_str() == id)
            .map(|(j, _)| j.clone())
            .collect();
        if c.is_empty() {
            m.insert(job.id.clone(), id.to_string());
        }
        c
    };
    if !candidates.is_empty() {
        for jid in candidates {
            if let Some(j) = store.job(&jid).await?
                && !matches!(
                    j.status,
                    JobStatus::Done | JobStatus::Failed | JobStatus::Cancelled
                )
            {
                return Ok(Err(j));
            }
        }
        // Only other stores' Jobs (tests open several): claim it for this one.
        lock()?.insert(job.id.clone(), id.to_string());
    }
    let guard = InFlight(job.id.clone());
    store.save_job(&job).await?;
    Ok(Ok(Prepared {
        job,
        agent,
        card,
        plan,
        guard,
    }))
}

/// Runs one prepared write to the end and returns the final Job.
async fn run(store: &Store, runner: &AgentRunner, p: Prepared) -> Job {
    let Prepared {
        mut job,
        agent,
        card,
        plan,
        guard,
    } = p;
    let _guard = guard;
    job.status = JobStatus::Writing;
    job.updated_at = now();
    let _ = store.save_job(&job).await;
    let _ = store
        .set_recipe_status(&card.id, RecipeStatus::Writing)
        .await;

    let result = async {
        let draft = write_draft(runner, agent, &card, plan.as_ref()).await?;
        let mut recipe = Recipe {
            id: card.id.clone(),
            draft,
            picture: DishPicture::default(),
            ingredient_icons: Default::default(),
            warnings: vec![],
            origin: card.origin.clone(),
            created_at: now(),
        };
        crate::pictures::dress_recipe(&mut recipe);
        store.save_recipe(&recipe).await
    }
    .await;

    match result {
        Ok(()) => {
            job.status = JobStatus::Done;
            job.step_label = format!("{} is ready", card.title);
        }
        Err(e) => {
            // A rewrite that failed leaves the Recipe already saved in place, still ready.
            let status = match store.recipe(&card.id).await {
                Ok(Some(_)) => RecipeStatus::Ready,
                _ => RecipeStatus::Failed,
            };
            let _ = store.set_recipe_status(&card.id, status).await;
            job.status = JobStatus::Failed;
            job.step_label = format!("Couldn't write {}", card.title);
            job.error = Some(e.message);
        }
    }
    job.updated_at = now();
    let _ = store.save_job(&job).await;
    job
}

/// Asks the Agent for the card's Recipe: schema-checked by the runner, then [`check_draft`]; a draft that
/// fails the check gets one more run with the problem named. Writing a Recipe needs no tool ([`NO_TOOLS`]).
pub async fn write_draft(
    runner: &AgentRunner,
    agent: AgentKind,
    card: &RecipeCard,
    plan: Option<&Plan>,
) -> Result<RecipeDraft> {
    let prompt = prompt_for(card, plan);
    // Demo mode answers from its bundled recipe set, through the same checks (ticket #94).
    let (mut draft, out) = if agent == AgentKind::Demo {
        crate::agent::demo::answer(&crate::agent::demo::recipe(card)?)?
    } else {
        runner
            .run_json::<RecipeDraft>(agent, &prompt, &[], NO_TOOLS)
            .await?
    };
    let problem = match check_draft(&mut draft, card, plan) {
        Ok(()) => return Ok(draft),
        Err(p) => p,
    };
    if agent == AgentKind::Demo {
        // The same set gives the same answer again: no retry, say why.
        return Err(CoreError::new(
            ErrorCode::AgentFailed,
            format!(
                "The demo recipe for {} doesn't fit your Plan: {problem}",
                card.title
            ),
        ));
    }
    let retry = format!(
        "{prompt}\n\n{}",
        JSON_RETRY.render(&[("error", &problem), ("previous", out.text.trim())])
    );
    let (mut draft, _) = runner
        .run_json::<RecipeDraft>(agent, &retry, &[], NO_TOOLS)
        .await?;
    check_draft(&mut draft, card, plan).map_err(|p| {
        CoreError::new(
            ErrorCode::AgentFailed,
            format!("The recipe your AI wrote still had a problem after one retry: {p}"),
        )
    })?;
    Ok(draft)
}

/// The full-Recipe prompt for a card and the Plan.
pub fn prompt_for(card: &RecipeCard, plan: Option<&Plan>) -> String {
    let none = || "none".to_string();
    let avoid_allergens = plan.map(|p| words(&p.avoid_allergens)).unwrap_or_else(none);
    let avoid_ingredients = plan
        .filter(|p| !p.avoid_ingredients.is_empty())
        .map(|p| p.avoid_ingredients.join(", "))
        .unwrap_or_else(none);
    let notes = plan
        .map(|p| p.notes.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(none);
    let base = BASE_SERVINGS.to_string();
    RECIPE_PROMPT.render(&[
        ("title", &card.title),
        ("subtitle", &card.subtitle),
        ("total_minutes", &card.total_minutes.to_string()),
        ("calories", &card.calories.to_string()),
        ("difficulty", &word(&card.difficulty)),
        ("tags", &list(&card.tags)),
        ("preferences", &words(&card.preferences)),
        ("main_protein", &card.main_protein),
        ("avoid_allergens", &avoid_allergens),
        ("avoid_ingredients", &avoid_ingredients),
        ("notes", &notes),
        ("base_servings", &base),
    ])
}

/// Checks what the schema can't and tidies what is safe to tidy. The card's fields win (the recipe page
/// matches the Menu card); steps are renumbered 1, 2, 3; unknown ingredient refs and non-positive timers are
/// dropped; `to_taste` loses its amount; step titles are trimmed (an empty one is dropped). The allergens are
/// decided by [`crate::allergens::derive`], whatever the Agent listed, and the nutrition worked out by
/// [`crate::nutrition::derive`] (the Agent's figures only where the core's table can't give one). Missing amounts, duplicate ids, empty
/// lists and anything on the Plan's avoid-lists (an avoided allergen in the derived list included) are errors
/// (worth a retry).
pub fn check_draft(
    draft: &mut RecipeDraft,
    card: &RecipeCard,
    plan: Option<&Plan>,
) -> std::result::Result<(), String> {
    draft.title = card.title.clone();
    draft.subtitle = card.subtitle.clone();
    draft.total_minutes = card.total_minutes;
    draft.difficulty = card.difficulty;
    draft.tags = card.tags.clone();
    draft.preferences = card.preferences.clone();
    draft.main_protein = card.main_protein.clone();
    if draft.prep_minutes > draft.total_minutes {
        draft.prep_minutes = draft.total_minutes;
    }

    let mut problems = Vec::new();
    if draft.base_servings == 0 {
        problems.push("baseServings must be at least 1".to_string());
    }
    if draft.ingredients.is_empty() {
        problems.push("the recipe has no ingredients".to_string());
    }
    if draft.steps.is_empty() {
        problems.push("the recipe has no steps".to_string());
    }
    let mut ids = HashSet::new();
    for ing in &mut draft.ingredients {
        if ing.id.trim().is_empty() || !ids.insert(ing.id.clone()) {
            problems.push(format!(
                "ingredient id \"{}\" is empty or used twice",
                ing.id
            ));
        }
        match (ing.unit, ing.amount) {
            (Unit::ToTaste, _) => ing.amount = None,
            (Unit::Pinch, None) => ing.amount = Some(1.0),
            (_, None) => problems.push(format!(
                "{} ({}) has no amount; only to_taste may have a null amount",
                ing.name, ing.id
            )),
            (_, Some(a)) if !(a.is_finite() && a > 0.0) => {
                problems.push(format!("{} ({}) has amount {a}", ing.name, ing.id))
            }
            _ => {}
        }
        if ing.note.as_deref().is_some_and(|n| n.trim().is_empty()) {
            ing.note = None;
        }
    }
    crate::allergens::derive(draft);
    crate::nutrition::derive(draft);
    for (i, step) in draft.steps.iter_mut().enumerate() {
        step.index = i as u32 + 1;
        step.ingredient_ids.retain(|id| ids.contains(id));
        if step
            .timer_minutes
            .is_some_and(|t| !(t.is_finite() && t > 0.0))
        {
            step.timer_minutes = None;
        }
        step.title = step
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string);
        if step.text.trim().is_empty() {
            problems.push(format!("step {} has no text", i + 1));
        }
    }

    if let Some(plan) = plan {
        for a in &draft.allergens {
            if plan.avoid_allergens.contains(a) {
                let names: Vec<&str> = draft
                    .ingredients
                    .iter()
                    .filter(|i| i.contains.contains(a))
                    .map(|i| i.name.as_str())
                    .collect();
                problems.push(format!(
                    "{} contains {}, which the cook never eats",
                    names.join(", "),
                    word(a)
                ));
            }
        }
        for avoid in &plan.avoid_ingredients {
            for ing in &draft.ingredients {
                if mentions(&ing.name, avoid) {
                    problems.push(format!(
                        "{} is on the cook's never-use list ({avoid})",
                        ing.name
                    ));
                }
            }
        }
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

/// What to tell the person about a Recipe, in sentences for the screens. First what it contains that they avoid:
/// [`check_draft`] refuses a Recipe the Agent writes for the same things, but a Video import is the person's own choice,
/// and a Plan can change after a Recipe is written. Then, for someone who avoids wheat, to check the label of what has
/// none only because it is "gluten-free".
pub fn warnings(draft: &RecipeDraft, plan: &Plan) -> Vec<String> {
    let mut avoided: Vec<String> = draft
        .allergens
        .iter()
        .filter(|a| plan.avoid_allergens.contains(a))
        .map(word)
        .collect();
    for ing in &draft.ingredients {
        let name = ing.name.trim().to_lowercase();
        let never = plan
            .avoid_ingredients
            .iter()
            .any(|f| mentions(&ing.name, f));
        if never && !avoided.contains(&name) {
            avoided.push(name);
        }
    }
    let mut lines = match avoided.split_last() {
        None => vec![],
        Some((only, [])) => vec![format!("Contains {only}, which you avoid.")],
        Some((last, first)) => vec![format!(
            "Contains {} and {last}, which you avoid.",
            first.join(", ")
        )],
    };
    if plan.avoid_allergens.contains(&Allergen::Wheat)
        && draft.ingredients.iter().any(wheat_claimed_away)
    {
        lines.push(
            "Gluten-free products can still contain wheat starch. Check the label if you are allergic to wheat."
                .to_string(),
        );
    }
    lines
}

/// A snake_case enum value in words ("tree_nuts" → "tree nuts").
fn word<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s.replace('_', " "),
        _ => String::new(),
    }
}

fn words<T: Serialize>(v: &[T]) -> String {
    if v.is_empty() {
        "none".into()
    } else {
        v.iter().map(word).collect::<Vec<_>>().join(", ")
    }
}

fn list(v: &[String]) -> String {
    if v.is_empty() {
        "none".into()
    } else {
        v.join(", ")
    }
}

fn unique() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", nanos, N.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_has_every_value() {
        let p = RECIPE_PROMPT.render(&[]);
        for key in RECIPE_PROMPT.placeholders() {
            assert!(p.contains(&format!("{{{{{key}}}}}")));
        }
        let vars: Vec<(&str, &str)> = RECIPE_PROMPT
            .placeholders()
            .into_iter()
            .map(|k| (k, "X"))
            .collect();
        assert!(!RECIPE_PROMPT.render(&vars).contains("{{"));
    }
}
