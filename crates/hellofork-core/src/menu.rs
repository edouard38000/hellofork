//! Menu writing (ticket #8): the person's Agent writes a week's Menu cards from the Plan, and a replacement card
//! for a swap. Each runs as a Job in the background: `menu.writeMenu` / `menu.swapCard` return the Job at once,
//! the screens poll `menu.getMenu` (cards appear as they are stored) and `jobs.get`. Each card's picture is drawn
//! by the core from the card itself ([`crate::pictures`]), with no network call.
//!
//! The job shape (save the Job at each step, end it as done or failed with the error as its reason, never panic
//! the task) is lifted from the earlier recipe-video project's ingest pipeline (`app/src/pipeline.rs`: `run` and `set`).
//!
//! Full Recipes behind the cards are ticket #9's (`recipe.write`): cards are stored with `recipeStatus: card`.
//!
//! Reading a Menu (ticket #55, [`view`] and [`annotate`]) adds what the stored rows don't hold: each card's
//! label, the order "Pick for me" takes the cards in, and a failed Menu's reason.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::sync::{Mutex, OnceLock};

use crate::agent::prompts::{JSON_RETRY, MENU_CARDS, MENU_MORE, SWAP_CARD};
use crate::agent::{AgentRunner, slug};
use crate::error::{CoreError, ErrorCode, Result};
use crate::store::{CardSource, Store, now};
use crate::types::*;
use crate::weeks;

/// Cards on offer per recipe the Plan picks (the meal-kit service shows far more than you pick).
pub const CARDS_PER_PICK: usize = 3;

/// How many cards the Agent writes for a Plan: about 3x recipes per week, 6 to 18.
pub fn card_count(plan: &Plan) -> usize {
    (plan.recipes_per_week as usize * CARDS_PER_PICK).clamp(6, 18)
}

/// Cards up to this many minutes get the `quick` label.
pub const QUICK_MINUTES: u32 = 25;
/// Cards up to this many calories per serving get the `light` label.
pub const LIGHT_CALORIES: u32 = 650;
/// A failed Menu's reason when no failed Menu job of that week says why.
pub const FAILED_WITHOUT_REASON: &str =
    "Your Agent stopped before this Menu was done. Write it again.";
/// Why a Demo Menu or swap has no card when every demo recipe left that fits the Plan is one the person rated 1 or 2
/// stars (ticket #108).
pub const DEMO_ALL_RATED_LOW: &str = "Every demo recipe left that fits your Plan is one you rated 1 or 2 stars. \
     Change a Rating, or loosen your Plan.";
/// A Demo Menu's reason when no demo recipe fits the Plan.
pub const DEMO_NONE_FIT: &str = "None of the demo recipes fit your Plan's diet and avoid-lists. Loosen your Plan, \
     or pick a real Agent in Settings.";
/// How many recent Menu jobs [`annotate`] looks through for a failed Menu's reason.
const REASON_LOOKBACK: u32 = 50;

/// The Menu and swap jobs running in this process: job id → (kind, week). A job saved as running but missing
/// here was cut off (the app closed mid-run), see [`MenuWriter::settle`].
fn running() -> &'static Mutex<HashMap<String, (JobKind, String)>> {
    static RUNNING: OnceLock<Mutex<HashMap<String, (JobKind, String)>>> = OnceLock::new();
    RUNNING.get_or_init(Default::default)
}

/// Serializes "check what runs, then start": two presses (desktop and phone) can't both start a job. Past
/// weeks' re-add takes it too, so a brought-back card can't land between a rewrite's checks and its start.
pub(crate) fn start_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(Default::default)
}

/// Adds a card the person brought (a Video import, a Past weeks re-add) at the end of `week`'s Menu. A Menu with
/// no cards, never written or failed before any, becomes `ready` with this one card; a Menu the Agent is still
/// writing keeps writing. If the card can't be stored, the Menu goes back to the status and job it had.
///
/// The caller holds [`start_lock`] from its own reads to here, so "Write my Menu" can't start in between and
/// leave a Menu it is writing marked `ready`. Nothing here takes the lock.
pub(crate) async fn add_card_locked(
    store: &Store,
    week: &str,
    card: &RecipeCard,
    source: CardSource,
) -> Result<()> {
    let before = store.menu(week).await?;
    let has_no_cards =
        before.cards.is_empty() && matches!(before.status, MenuStatus::Empty | MenuStatus::Failed);
    if has_no_cards {
        // Set before the card lands: `add_card_from` would otherwise open the Menu as `writing` and leave it
        // there if anything after it failed.
        store.set_menu_status(week, MenuStatus::Ready, None).await?;
    }
    if let Err(e) = store.add_card_from(week, card, source).await {
        if has_no_cards {
            let _ = store
                .set_menu_status(week, before.status, before.job_id.as_deref())
                .await;
        }
        return Err(e);
    }
    Ok(())
}

fn is_running(job_id: &str) -> bool {
    running()
        .lock()
        .map(|r| r.contains_key(job_id))
        .unwrap_or(false)
}

fn running_in(week: &str, kind: JobKind) -> bool {
    running()
        .lock()
        .map(|r| r.values().any(|(k, w)| *k == kind && w == week))
        .unwrap_or(false)
}

/// Registers a job as running until dropped (also on a panic in the task).
struct Running(String);

impl Running {
    fn new(job: &Job) -> Self {
        if let Ok(mut r) = running().lock() {
            r.insert(
                job.id.clone(),
                (job.kind, job.week.clone().unwrap_or_default()),
            );
        }
        Self(job.id.clone())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Ok(mut r) = running().lock() {
            r.remove(&self.0);
        }
    }
}

/// What a Menu or swap job needs: the store and the person's Agent.
#[derive(Debug, Clone)]
pub struct MenuWriter {
    pub store: Store,
    pub runner: AgentRunner,
    pub agent: AgentKind,
}

impl MenuWriter {
    /// Starts writing `week`'s Menu: clears the Agent's cards and their picks (cards the person brought there,
    /// from Past weeks or a video, stay with their picks), saves a `menu` Job and runs it in the background. A Menu already being written returns its running Job instead of starting a second one.
    pub async fn start_menu(&self, week: &str) -> Result<Job> {
        let week = weeks::parse(week)?;
        if weeks::kind(&week, weeks::today())? == WeekKind::Past {
            return Err(invalid("a past week's Menu can't be rewritten"));
        }
        let plan = self.plan().await?;
        let _lock = start_lock().lock().await;
        self.settle(&week).await?;
        let menu = self.store.menu(&week).await?;
        if menu.status == MenuStatus::Writing
            && let Some(id) = &menu.job_id
            && let Some(job) = self.store.job(id).await?
            && !is_final(job.status)
        {
            return Ok(job);
        }
        if running_in(&week, JobKind::Swap) {
            return Err(invalid(
                "Your Agent is still swapping a recipe. Try again when it's done.",
            ));
        }
        let count = card_count(&plan);
        let job = new_job(
            JobKind::Menu,
            &week,
            format!("Your Agent is writing {count} recipes"),
            Some(Progress {
                done: 0,
                total: count as u32,
            }),
        );
        self.store.save_job(&job).await?;
        self.store.start_menu(&week, Some(&job.id)).await?;
        let writer = self.clone();
        let started = job.clone();
        let guard = Running::new(&job);
        tokio::spawn(async move {
            let _guard = guard;
            writer.run_menu(started, plan, count).await
        });
        Ok(job)
    }

    /// Starts writing a replacement for one card of `week`'s Menu as a `swap` Job. When it is done the new card
    /// sits in the old card's place (and takes its pick); `Job.recipeId` is the new card's id.
    pub async fn start_swap(&self, week: &str, recipe_id: &str) -> Result<Job> {
        let week = weeks::parse(week)?;
        if weeks::kind(&week, weeks::today())? == WeekKind::Past {
            return Err(invalid("a past week's Menu can't change"));
        }
        let plan = self.plan().await?;
        let _lock = start_lock().lock().await;
        self.settle(&week).await?;
        if self.store.menu(&week).await?.status == MenuStatus::Writing {
            return Err(invalid(
                "Your Agent is still writing this Menu. Swap when it's done.",
            ));
        }
        let old = self.store.card(&week, recipe_id).await?.ok_or_else(|| {
            CoreError::new(ErrorCode::NotFound, format!("card {recipe_id} in {week}"))
        })?;
        let job = new_job(
            JobKind::Swap,
            &week,
            "Your Agent is writing another recipe".into(),
            None,
        );
        self.store.save_job(&job).await?;
        let writer = self.clone();
        let started = job.clone();
        let guard = Running::new(&job);
        tokio::spawn(async move {
            let _guard = guard;
            writer.run_swap(started, plan, old).await
        });
        Ok(job)
    }

    /// A Menu left `writing` by a job that no longer runs (HelloFork closed mid-run) becomes `failed`, with its
    /// job, so the Menu screen offers to write it again instead of waiting forever. `menu.getMenu` calls it.
    pub async fn settle(&self, week: &str) -> Result<()> {
        settle(&self.store, week).await
    }

    async fn plan(&self) -> Result<Plan> {
        self.store
            .plan()
            .await?
            .ok_or_else(|| invalid("Pick a Plan before the Menu."))
    }

    async fn run_menu(&self, job: Job, plan: Plan, count: usize) {
        let week = job.week.clone().unwrap_or_default();
        let outcome = self.menu_steps(&job, &plan, count).await;
        let job = match outcome {
            Ok(n) => {
                let _ = self
                    .store
                    .set_menu_status(&week, MenuStatus::Ready, None)
                    .await;
                Job {
                    status: JobStatus::Done,
                    step_label: format!("{n} recipes on your Menu"),
                    progress: Some(Progress {
                        done: n as u32,
                        total: n as u32,
                    }),
                    ..job
                }
            }
            Err(e) => {
                let _ = self
                    .store
                    .set_menu_status(&week, MenuStatus::Failed, None)
                    .await;
                failed(job, e)
            }
        };
        let _ = self.save(job).await;
        self.write_recipes(&week);
    }

    /// Starts writing the week's missing full Recipes in the background, picked cards first (ticket #9).
    fn write_recipes(&self, week: &str) {
        let store = self.store.clone();
        let runner = self.runner.clone();
        let week = week.to_string();
        tokio::spawn(async move {
            let _ = crate::recipes::write_week(&store, &runner, &week).await;
        });
    }

    /// Asks the Agent for the cards and stores them. Returns the number of cards.
    async fn menu_steps(&self, job: &Job, plan: &Plan, count: usize) -> Result<usize> {
        let week = job.week.as_deref().unwrap_or_default();
        // Ticket #108: the person's Ratings go into the prompt; a dish rated 1-2 stars never comes back.
        let ratings = crate::cookbook::Ratings::of(&self.store).await?;
        let prompt = ratings.add_to(menu_prompt(plan, count));
        // Not a dish the person already brought onto this Menu, nor one they rated low.
        let brought: HashSet<String> = self
            .store
            .cards(week)
            .await?
            .iter()
            .map(|c| norm(&c.title))
            .collect();
        let low = ratings.low_keys();
        let kept: HashSet<String> = brought.union(&low).cloned().collect();
        let demo = || crate::agent::demo::menu(plan, count, &kept);
        let cards = self.draft_cards(&prompt, plan, &kept, &demo).await?;
        if cards.is_empty() {
            let low_only = !crate::agent::demo::menu(plan, count, &brought)
                .cards
                .is_empty();
            return Err(CoreError::new(
                ErrorCode::AgentFailed,
                if self.agent == AgentKind::Demo && low_only {
                    DEMO_ALL_RATED_LOW
                } else if self.agent == AgentKind::Demo {
                    DEMO_NONE_FIT
                } else {
                    "the Agent wrote no cards that fit your Plan"
                },
            ));
        }
        // Ticket #122: a dropped rated-low dish doesn't leave the Menu short.
        let cards = self
            .fill_short(week, cards, plan, count, &ratings, &kept, &demo)
            .await;
        let cards: Vec<RecipeCard> = cards.into_iter().take(count).collect();
        for card in &cards {
            self.store.add_card(week, card).await?;
        }
        Ok(cards.len())
    }

    /// Ticket #122: a Menu that comes up short once the person rated something 1-2 stars (the Agent wrote exactly
    /// the cards asked for and the core dropped a disliked one) asks the Agent once more for the missing cards,
    /// naming every card the Menu already has ([`MENU_MORE`]). Without a low Rating a short Menu costs no extra
    /// run; a failed ask keeps the short Menu. Demo leaves rated-low dishes out up front.
    #[allow(clippy::too_many_arguments)]
    async fn fill_short(
        &self,
        week: &str,
        mut cards: Vec<RecipeCard>,
        plan: &Plan,
        count: usize,
        ratings: &crate::cookbook::Ratings,
        kept: &HashSet<String>,
        demo: &(dyn Fn() -> MenuDraft + Sync),
    ) -> Vec<RecipeCard> {
        if cards.len() >= count || ratings.low.is_empty() || self.agent == AgentKind::Demo {
            return cards;
        }
        // The cards kept on the Menu (brought or saved) and this run's.
        let Ok(on_menu) = self.store.cards(week).await else {
            return cards;
        };
        let have: Vec<String> = on_menu
            .iter()
            .chain(&cards)
            .map(|c| format!("- {}", c.title))
            .collect();
        let prompt = format!(
            "{}\n\n{}",
            ratings.add_to(menu_prompt(plan, count - cards.len())),
            MENU_MORE.render(&[("have", &have.join("\n"))])
        );
        let mut taken = kept.clone();
        taken.extend(cards.iter().map(|c| norm(&c.title)));
        if let Ok(more) = self.draft_cards(&prompt, plan, &taken, demo).await {
            cards.extend(more);
        }
        cards
    }

    async fn run_swap(&self, job: Job, plan: Plan, old: RecipeCard) {
        let job = match self.swap_steps(&job, &plan, &old).await {
            Ok(card) => Job {
                status: JobStatus::Done,
                step_label: format!("Swapped in {}", card.title),
                recipe_id: Some(card.id),
                ..job
            },
            Err(e) => failed(job, e),
        };
        let week = job.week.clone().unwrap_or_default();
        let _ = self.save(job).await;
        self.write_recipes(&week);
    }

    async fn swap_steps(&self, job: &Job, plan: &Plan, old: &RecipeCard) -> Result<RecipeCard> {
        let week = job.week.as_deref().unwrap_or_default();
        let others = self.store.cards(week).await?;
        // Ticket #108: the person's Ratings go into the prompt; a dish rated 1-2 stars never comes back.
        let ratings = crate::cookbook::Ratings::of(&self.store).await?;
        let prompt = ratings.add_to(swap_prompt(plan, old, &others));
        // Not the card going out, nor any other card of the week, nor a dish rated low.
        let on_menu: HashSet<String> = others.iter().map(|c| norm(&c.title)).collect();
        let low = ratings.low_keys();
        let taken: HashSet<String> = on_menu.union(&low).cloned().collect();
        // Demo: the rated-low dishes are left out without moving where the swap starts in its ranked list.
        let demo = || crate::agent::demo::swap(plan, old, &on_menu, &low);
        let cards = self.draft_cards(&prompt, plan, &taken, &demo).await?;
        if cards.is_empty() {
            return Err(CoreError::new(
                ErrorCode::AgentFailed,
                if self.agent == AgentKind::Demo && crate::agent::demo::fitting_count(plan) == 0 {
                    DEMO_NONE_FIT
                } else if self.agent == AgentKind::Demo
                    && !crate::agent::demo::swap(plan, old, &on_menu, &HashSet::new())
                        .cards
                        .is_empty()
                {
                    DEMO_ALL_RATED_LOW
                } else if self.agent == AgentKind::Demo {
                    "every demo recipe that fits your Plan is already on this Menu"
                } else {
                    "the Agent's new card repeated the Menu or broke your Plan"
                },
            ));
        }
        // Ticket #163: another write (a swap, a background Recipe, the phone) may have landed one of these dishes
        // while the Agent wrote. The store checks for a repeated dish inside the swap's write transaction and
        // brings the next card instead; when every card repeats the Menu, the swap fails as it always has.
        self.store
            .replace_card_from(week, &old.id, &cards)
            .await
            .map_err(|e| match e.code {
                ErrorCode::Invalid => CoreError::new(
                    ErrorCode::AgentFailed,
                    "the Agent's new card repeated the Menu",
                ),
                _ => e,
            })
    }

    /// Runs the Agent on `prompt` and turns its answer into cards ([`cards_from_draft`]). When a card breaks
    /// the Plan's tastes or diet ([`card_problems`]), the Agent gets one more run with the problems named, as a
    /// Recipe does with an allergen. The first answer's good cards stay, the retry's new cards that fit come
    /// after them; no card breaking the Plan is kept. In Demo mode `demo` gives the answer instead of a run
    /// ([`Self::ask`]).
    async fn draft_cards(
        &self,
        prompt: &str,
        plan: &Plan,
        taken: &HashSet<String>,
        demo: &(dyn Fn() -> MenuDraft + Sync),
    ) -> Result<Vec<RecipeCard>> {
        let (draft, out) = self.ask(prompt, demo).await?;
        let cards = cards_from_draft(draft, plan, self.agent, taken);
        let problems: Vec<String> = cards.iter().flat_map(|c| card_problems(c, plan)).collect();
        let fits = |c: &RecipeCard| card_problems(c, plan).is_empty();
        let mut good: Vec<RecipeCard> = cards.into_iter().filter(fits).collect();
        if problems.is_empty() {
            return Ok(good);
        }
        let retry = format!(
            "{prompt}\n\n{}",
            JSON_RETRY.render(&[
                ("error", &format!("{}.", problems.join("; "))),
                ("previous", out.text.trim()),
            ])
        );
        // The first answer's good cards stay; the retry's cards fill in after them, no dish twice.
        if let Ok((draft, _)) = self.ask(&retry, demo).await {
            let mut seen = taken.clone();
            seen.extend(good.iter().map(|c| norm(&c.title)));
            good.extend(
                cards_from_draft(draft, plan, self.agent, &seen)
                    .into_iter()
                    .filter(fits),
            );
        }
        Ok(good)
    }

    /// The Agent's answer to a Menu or swap prompt; in Demo mode, `demo`'s answer, validated like a run's
    /// ([`crate::agent::demo::answer`]) and never a process.
    async fn ask(
        &self,
        prompt: &str,
        demo: &(dyn Fn() -> MenuDraft + Sync),
    ) -> Result<(MenuDraft, crate::agent::RunOutput)> {
        if self.agent == AgentKind::Demo {
            return crate::agent::demo::answer(&demo());
        }
        self.runner
            .run_json::<MenuDraft>(self.agent, prompt, &[], &[])
            .await
    }

    async fn save(&self, job: Job) -> Result<()> {
        self.store
            .save_job(&Job {
                updated_at: now(),
                ..job
            })
            .await
    }
}

/// See [`MenuWriter::settle`].
pub async fn settle(store: &Store, week: &str) -> Result<()> {
    let menu = store.menu(week).await?;
    if menu.status != MenuStatus::Writing {
        return Ok(());
    }
    let Some(id) = menu.job_id else {
        return Ok(());
    };
    if is_running(&id) {
        return Ok(());
    }
    if let Some(job) = store.job(&id).await?
        && !is_final(job.status)
    {
        store
            .save_job(&Job {
                status: JobStatus::Failed,
                step_label: "Stopped".into(),
                error: Some(
                    "HelloFork closed while your Agent was writing. Write it again.".into(),
                ),
                updated_at: now(),
                ..job
            })
            .await?;
        store
            .set_menu_status(&menu.week, MenuStatus::Failed, None)
            .await?;
    }
    Ok(())
}

/// The Menu prompt for a Plan (`prompts/menu_cards.v4.txt`).
pub fn menu_prompt(plan: &Plan, count: usize) -> String {
    let count = count.to_string();
    let per_week = plan.recipes_per_week.to_string();
    let people = plan.people.to_string();
    let v = PlanVars::of(plan);
    MENU_CARDS.render(&[
        ("count", &count),
        ("recipes_per_week", &per_week),
        ("people", &people),
        ("plan", &v.plan),
        ("avoid", &v.avoid),
        ("diet", &v.diet),
        ("likes", &v.likes),
        ("dislikes", &v.dislikes),
        ("goals", &v.goals),
        ("notes", &v.notes),
    ])
}

/// The swap prompt (`prompts/swap_card.v4.txt`): the Plan, the card going out and the rest of the week.
pub fn swap_prompt(plan: &Plan, old: &RecipeCard, menu: &[RecipeCard]) -> String {
    let people = plan.people.to_string();
    let v = PlanVars::of(plan);
    let old_text = format!(
        "{} {} (main protein: {})",
        old.title, old.subtitle, old.main_protein
    );
    let others: Vec<String> = menu
        .iter()
        .filter(|c| c.id != old.id)
        .map(|c| format!("- {} {} ({})", c.title, c.subtitle, c.main_protein))
        .collect();
    let others = if others.is_empty() {
        "(nothing else yet)".to_string()
    } else {
        others.join("\n")
    };
    SWAP_CARD.render(&[
        ("people", &people),
        ("plan", &v.plan),
        ("old", &old_text),
        ("others", &others),
        ("avoid", &v.avoid),
        ("diet", &v.diet),
        ("likes", &v.likes),
        ("dislikes", &v.dislikes),
        ("goals", &v.goals),
        ("notes", &v.notes),
    ])
}

/// The Plan's values for the Menu and swap prompts.
struct PlanVars {
    /// The Plan as prompt lines.
    plan: String,
    /// The "never use" list.
    avoid: String,
    /// The diet as a rule, after "the person".
    diet: String,
    likes: String,
    dislikes: String,
    /// The goals and nutrition goals as rule lines ([`crate::goals::prompt_lines`]), or nothing.
    goals: String,
    /// The person's notes line, or nothing.
    notes: String,
}

impl PlanVars {
    fn of(plan: &Plan) -> Self {
        let prefs: Vec<&str> = plan
            .preferences
            .iter()
            .map(|p| preference_label(*p))
            .collect();
        let avoid = avoid_list(plan);
        let diet = match plan.diet {
            Some(d) => d.rule().to_string(),
            None => "hasn't named a diet: follow the preferences".to_string(),
        };
        let likes = tastes_text(&plan.tastes.likes, "nothing in particular");
        let dislikes = tastes_text(&plan.tastes.dislikes, "nothing");
        let plan_text = format!(
            "- Preferences: {}\n- Diet: {}\n- People per meal: {}\n- Recipes they will cook this week: {}\n- Never use: {}\n- Likes: {}\n- Dislikes: {}\n- Goals: {}\n- Nutrition goals: {}",
            if prefs.is_empty() {
                "anything".to_string()
            } else {
                prefs.join(", ")
            },
            plan.diet.map(|d| d.label()).unwrap_or("not said"),
            plan.people,
            plan.recipes_per_week,
            avoid,
            likes,
            dislikes,
            crate::goals::labels(&plan.goals, Goal::label),
            crate::goals::labels(&plan.nutrition_goals, NutritionGoal::label),
        );
        let notes = plan.notes.trim();
        let notes = if notes.is_empty() {
            String::new()
        } else {
            format!("- Also from the person: {notes}")
        };
        Self {
            plan: plan_text,
            avoid,
            diet,
            likes,
            dislikes,
            goals: crate::goals::prompt_lines(plan),
            notes,
        }
    }
}

/// Tastes grouped by kind, in words ("cuisines: Italian, Thai; proteins: tofu"), or `none` when empty.
pub fn tastes_text(tastes: &[Taste], none: &str) -> String {
    let group = |name: &str, pick: fn(&Taste) -> bool| {
        let words: Vec<&str> = tastes
            .iter()
            .filter(|t| pick(t))
            .map(|t| t.label())
            .collect();
        (!words.is_empty()).then(|| format!("{name}: {}", words.join(", ")))
    };
    let parts: Vec<String> = [
        group("cuisines", |t| matches!(t, Taste::Cuisine(_))),
        group("proteins", |t| matches!(t, Taste::Protein(_))),
        group("dish types", |t| matches!(t, Taste::DishType(_))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        none.to_string()
    } else {
        parts.join("; ")
    }
}

/// What a card does against the Plan's dislikes and diet, in words for the Agent's retry: a disliked
/// protein as its main protein, a disliked cuisine or dish type named in its title, a protein the
/// diet excludes. Empty when the card fits. (Cuisine and dish type are only caught when the title names them;
/// the prompt carries the rest.)
pub fn card_problems(card: &RecipeCard, plan: &Plan) -> Vec<String> {
    let title = norm(&card.title);
    // A protein by the card's main protein only: "Cauliflower Steak" or "with Green Beans" are not meat or
    // beans.
    let protein = norm(&card.main_protein);
    let names = |t: Taste| {
        let text = if matches!(t, Taste::Protein(_)) {
            &protein
        } else {
            &title
        };
        t.words().iter().any(|w| has_word(text, w))
    };
    let mut problems = Vec::new();
    for t in &plan.tastes.dislikes {
        if names(*t) {
            problems.push(format!(
                "\"{}\" serves {}, which the person dislikes; replace that card with one that has none",
                card.title,
                t.label()
            ));
        }
    }
    let diet = plan.diet.unwrap_or_default();
    for p in Protein::ALL {
        if !diet.allows(p)
            && !plan.tastes.dislikes.contains(&Taste::Protein(p))
            && names(Taste::Protein(p))
        {
            problems.push(format!(
                "\"{}\" serves {}, which a {} plan never has; replace that card with one that fits the diet",
                card.title,
                p.label(),
                diet.label()
            ));
        }
    }
    problems
}

/// The allergens and ingredients to avoid, in words ("peanuts, mushrooms"), or "nothing".
pub fn avoid_list(plan: &Plan) -> String {
    let mut words: Vec<String> = plan
        .avoid_allergens
        .iter()
        .map(|a| allergen_label(*a).to_string())
        .collect();
    words.extend(
        plan.avoid_ingredients
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
    );
    if words.is_empty() {
        "nothing".into()
    } else {
        words.join(", ")
    }
}

/// Turns the Agent's drafts into stored cards: new ids, no repeats (by title, nor of `taken` titles), and no
/// card that names an ingredient the Plan avoids in its title, subtitle or main protein.
pub fn cards_from_draft(
    draft: MenuDraft,
    plan: &Plan,
    agent: AgentKind,
    taken: &HashSet<String>,
) -> Vec<RecipeCard> {
    let avoid: Vec<String> = plan
        .avoid_ingredients
        .iter()
        .map(|s| norm(s.trim().trim_start_matches("no ")))
        .filter(|s| !s.is_empty())
        .collect();
    let mut seen = taken.clone();
    let mut cards = Vec::new();
    for d in draft.cards {
        let title = d.title.trim().to_string();
        if title.is_empty() || !seen.insert(norm(&title)) {
            continue;
        }
        let text = norm(&format!("{} {} {}", title, d.subtitle, d.main_protein));
        if avoid.iter().any(|a| has_word(&text, a)) {
            continue;
        }
        let subtitle = d.subtitle.trim().to_string();
        let main_protein = d.main_protein.trim().to_lowercase();
        let mut card = RecipeCard {
            id: recipe_id(&title),
            label: None,
            picture: crate::pictures::dish(&title, &subtitle, &main_protein),
            badges: Vec::new(),
            price_estimate: None,
            title,
            subtitle,
            total_minutes: d.total_minutes,
            calories: d.calories,
            difficulty: d.difficulty,
            tags: d.tags,
            preferences: d.preferences,
            main_protein,
            recipe_status: RecipeStatus::Card,
            origin: Origin::Agent { agent },
            cooked: false,
        };
        card.label = card_label(&card, false);
        cards.push(card);
    }
    cards
}

/// A week's Menu as the screens get it: settled ([`settle`]), then [`annotate`]d. `menu.getMenu` returns it.
pub async fn view(store: &Store, week: &str) -> Result<Menu> {
    let week = weeks::parse(week)?;
    settle(store, &week).await?;
    let menu = store.menu(&week).await?;
    annotate(store, menu).await
}

/// Adds to a stored Menu what its rows don't hold: each card's label ([`card_label`]), the "Pick for me" order
/// ([`suggested_picks`]) and, for a failed Menu, why it failed. Every Menu the API returns goes through it.
pub async fn annotate(store: &Store, mut menu: Menu) -> Result<Menu> {
    let cooked_before: HashSet<RecipeId> = store
        .past_weeks(weeks::today())
        .await?
        .into_iter()
        .filter(|w| w.week.id != menu.week)
        .flat_map(|w| w.picks)
        .filter(|c| c.cooked)
        .map(|c| c.id)
        .collect();
    for card in &mut menu.cards {
        card.label = card_label(card, cooked_before.contains(&card.id));
    }
    let plan = store.plan().await?;
    let prefs = plan
        .as_ref()
        .map(|p| p.preferences.clone())
        .unwrap_or_default();
    // The cards' badges are already the Plan's nutrition goals only: the store keeps them (ticket #142).
    // Ticket #107: the Save money goal takes the cheapest Price estimates first.
    let save_money = plan
        .as_ref()
        .is_some_and(|p| p.goals.contains(&Goal::SaveMoney));
    menu.suggested_picks = suggested_picks(&menu.cards, &prefs, save_money);
    menu.note = match &plan {
        Some(plan) if store.settings().await?.agent == Some(AgentKind::Demo) => {
            demo_note(&menu, plan)
        }
        _ => None,
    };
    menu.error = if menu.status == MenuStatus::Failed {
        Some(failure_reason(store, &menu).await?)
    } else {
        None
    };
    Ok(menu)
}

/// A Demo Menu's note: when the Menu is short of what a Menu offers ([`card_count`]) because fewer demo recipes fit
/// the Plan, how many did. Only for a Ready Menu with Demo's cards on it.
pub fn demo_note(menu: &Menu, plan: &Plan) -> Option<String> {
    let demo_cards = menu.cards.iter().any(|c| {
        c.origin
            == Origin::Agent {
                agent: AgentKind::Demo,
            }
    });
    if menu.status != MenuStatus::Ready || !demo_cards {
        return None;
    }
    let wanted = card_count(plan);
    if menu.cards.len() >= wanted {
        return None;
    }
    let fit = crate::agent::demo::fitting_count(plan);
    if fit >= wanted {
        return None;
    }
    let recipes = |n: usize| {
        if n == 1 {
            "1 demo recipe fits".to_string()
        } else {
            format!("{n} demo recipes fit")
        }
    };
    let picks = if fit < plan.recipes_per_week as usize {
        format!(
            " That's fewer than the {} recipes you cook a week.",
            plan.recipes_per_week
        )
    } else {
        String::new()
    };
    Some(format!(
        "Only {} your Plan's diet and avoid-lists, so this Menu has fewer cards than the {wanted} a Menu \
         offers.{picks} Loosen your Plan, or pick a real Agent in Settings for a full Menu.",
        recipes(fit)
    ))
}

/// Why a failed Menu failed: the reason on its Menu job (the one it names, else the newest Menu job of its week,
/// since a Menu failed at startup no longer names its job), or [`FAILED_WITHOUT_REASON`].
async fn failure_reason(store: &Store, menu: &Menu) -> Result<String> {
    let named = match &menu.job_id {
        Some(id) => store.job(id).await?,
        None => None,
    };
    let job = match named {
        Some(job) => Some(job),
        None => store
            .jobs_of_kind(JobKind::Menu, REASON_LOOKBACK)
            .await?
            .into_iter()
            .find(|j| j.week.as_deref() == Some(menu.week.as_str())),
    };
    Ok(job
        .filter(|j| j.status == JobStatus::Failed)
        .and_then(|j| j.error)
        .filter(|e| !e.trim().is_empty())
        .unwrap_or_else(|| FAILED_WITHOUT_REASON.into()))
}

/// A card's label, at most one, first match wins: cooked in an earlier week, from a video, quick, high protein,
/// light. Unknown minutes or calories (0) give no label.
pub fn card_label(card: &RecipeCard, cooked_before: bool) -> Option<CardLabel> {
    if cooked_before {
        Some(CardLabel::CookedBefore)
    } else if matches!(card.origin, Origin::VideoImport { .. }) {
        Some(CardLabel::FromVideo)
    } else if (1..=QUICK_MINUTES).contains(&card.total_minutes) {
        Some(CardLabel::Quick)
    } else if card.preferences.contains(&Preference::HighProtein) {
        Some(CardLabel::HighProtein)
    } else if (1..=LIGHT_CALORIES).contains(&card.calories) {
        Some(CardLabel::Light)
    } else {
        None
    }
}

/// Every card id once, in the order "Pick for me" takes them: the cards fitting the Plan's first preference,
/// then those fitting its next one, and so on, then every other card; each group in display order. With the
/// Save money goal (`cheapest_first`, ticket #107), each group runs from the cheapest full Price estimate per
/// serving up, then partial estimates (cheapest first: they leave out what can't be priced, often the main
/// protein), then cards without one (a card gets its estimate once its Recipe is written), ties in display order.
pub fn suggested_picks(
    cards: &[RecipeCard],
    prefs: &[Preference],
    cheapest_first: bool,
) -> Vec<RecipeId> {
    let mut order: Vec<RecipeId> = Vec::with_capacity(cards.len());
    let mut seen = HashSet::new();
    let groups = prefs
        .iter()
        .map(|p| cards.iter().filter(|c| c.preferences.contains(p)).collect())
        .chain(std::iter::once(cards.iter().collect::<Vec<_>>()));
    for mut group in groups {
        if cheapest_first {
            // A stable sort: equal prices keep display order.
            // Full estimates, then partial ones, then none; cheapest first within each.
            let key = |c: &RecipeCard| match &c.price_estimate {
                Some(e) => (u8::from(e.partial), e.per_serving_usd),
                None => (2, 0.0),
            };
            group.sort_by(|a: &&RecipeCard, b: &&RecipeCard| {
                let ((ra, pa), (rb, pb)) = (key(a), key(b));
                ra.cmp(&rb).then(pa.total_cmp(&pb))
            });
        }
        for card in group {
            if seen.insert(card.id.as_str()) {
                order.push(card.id.clone());
            }
        }
    }
    order
}

/// A new Recipe id from its title: "r_honey_garlic_chicken_3f9a".
pub fn recipe_id(title: &str) -> RecipeId {
    let base: String = slug(title).replace('-', "_").chars().take(40).collect();
    format!("r_{}_{:04x}", base.trim_end_matches('_'), unique() & 0xffff)
}

fn new_job(kind: JobKind, week: &str, step_label: String, progress: Option<Progress>) -> Job {
    let t = now();
    let prefix = match kind {
        JobKind::Swap => "swap",
        _ => "menu",
    };
    Job {
        id: format!("j_{prefix}_{:012x}", unique() & 0xffff_ffff_ffff),
        kind,
        status: JobStatus::Writing,
        step_label,
        progress,
        week: Some(week.to_string()),
        recipe_id: None,
        order_id: None,
        source_url: None,
        question: None,
        error: None,
        created_at: t.clone(),
        updated_at: t,
    }
}

fn failed(job: Job, e: CoreError) -> Job {
    Job {
        status: JobStatus::Failed,
        step_label: "Your Agent couldn't finish".into(),
        error: Some(e.message),
        ..job
    }
}

fn is_final(s: JobStatus) -> bool {
    matches!(
        s,
        JobStatus::Done | JobStatus::NoRecipe | JobStatus::Failed | JobStatus::Cancelled
    )
}

fn invalid(msg: &str) -> CoreError {
    CoreError::new(ErrorCode::Invalid, msg)
}

/// A random-enough number for ids (std's per-process random hasher keys, plus the clock).
fn unique() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    RandomState::new().hash_one(nanos)
}

/// Lowercase letters and digits, single spaces.
pub fn norm(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `phrase` appears in `text` as whole words (plural "s" allowed: "mushroom" matches "mushrooms").
pub(crate) fn has_word(text: &str, phrase: &str) -> bool {
    let padded = format!(" {text} ");
    let p = phrase.strip_suffix('s').unwrap_or(phrase);
    !p.is_empty() && (padded.contains(&format!(" {p} ")) || padded.contains(&format!(" {p}s ")))
}

pub fn preference_label(p: Preference) -> &'static str {
    match p {
        Preference::MeatAndVeggies => "Meat & Vegetables",
        Preference::Veggie => "Veggie (no meat or fish)",
        Preference::FamilyFriendly => "Family Favorites (kid-tested)",
        Preference::FitAndWholesome => "Balanced",
        Preference::QuickAndEasy => "Quick (30 minutes or less)",
        Preference::Pescatarian => "Pescatarian (fish, seafood and vegetables; no meat)",
        Preference::CalorieSmart => "Lighter (about 650 calories or less per serving)",
        Preference::HighProtein => "High Protein",
        Preference::CarbSmart => "Low Carb (lighter on carbs)",
        Preference::Mediterranean => "Mediterranean",
    }
}

pub fn allergen_label(a: Allergen) -> &'static str {
    match a {
        Allergen::Milk => "milk (dairy)",
        Allergen::Eggs => "eggs",
        Allergen::Fish => "fish",
        Allergen::Shellfish => "shellfish",
        Allergen::TreeNuts => "tree nuts",
        Allergen::Peanuts => "peanuts",
        Allergen::Wheat => "wheat (gluten)",
        Allergen::Soy => "soy",
        Allergen::Sesame => "sesame",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan {
            preferences: vec![Preference::MeatAndVeggies, Preference::QuickAndEasy],
            people: 2,
            recipes_per_week: 3,
            avoid_allergens: vec![Allergen::Peanuts],
            avoid_ingredients: vec!["mushrooms".into(), "pork".into()],
            notes: "We like it a little spicy.".into(),
            diet: None,
            tastes: Tastes::default(),
            goals: vec![],
            nutrition_goals: vec![],
        }
    }

    fn draft(title: &str, protein: &str) -> RecipeCardDraft {
        RecipeCardDraft {
            title: title.into(),
            subtitle: "with Rice".into(),
            total_minutes: 30,
            calories: 600,
            difficulty: Difficulty::Easy,
            tags: vec!["Quick".into()],
            preferences: vec![Preference::QuickAndEasy],
            main_protein: protein.into(),
        }
    }

    #[test]
    fn the_prompt_carries_the_plan_and_its_avoid_list() {
        let p = menu_prompt(&plan(), 9);
        assert!(p.contains("Write 9 recipe cards"));
        assert!(p.contains("pick 3 of them"));
        assert!(p.contains("Never use: peanuts, mushrooms, pork"));
        assert!(p.contains("Meat & Vegetables"));
        assert!(p.contains("We like it a little spicy."));
        assert!(!p.contains("photo"));
        assert!(!p.contains("{{"));
    }

    #[test]
    fn three_cards_per_pick_within_bounds() {
        let mut p = plan();
        assert_eq!(card_count(&p), 9);
        p.recipes_per_week = 2;
        assert_eq!(card_count(&p), 6);
        p.recipes_per_week = 6;
        assert_eq!(card_count(&p), 18);
    }

    #[test]
    fn cards_drop_repeats_and_avoided_ingredients() {
        let d = MenuDraft {
            cards: vec![
                draft("Honey Garlic Chicken", "chicken"),
                draft("honey garlic chicken!", "chicken"),
                draft("Creamy Mushroom Risotto", "arborio"),
                draft("Pork Carnitas Tacos", "pork"),
                draft("Shrimp Scampi", "shrimp"),
            ],
        };
        let cards = cards_from_draft(d, &plan(), AgentKind::Claude, &HashSet::new());
        let titles: Vec<&str> = cards.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["Honey Garlic Chicken", "Shrimp Scampi"]);
        assert!(cards[0].id.starts_with("r_honey_garlic_chicken_"));
        assert_ne!(cards[0].id, recipe_id("Honey Garlic Chicken"));
        assert_eq!(cards[0].recipe_status, RecipeStatus::Card);
        assert_eq!(
            cards[0].picture,
            crate::pictures::dish("Honey Garlic Chicken", "with Rice", "chicken")
        );
    }

    #[test]
    fn a_never_use_food_keeps_its_cards_off_the_menu_however_it_is_written() {
        let on_the_menu = |avoid: &str, title: &str| {
            let p = Plan {
                avoid_ingredients: vec![avoid.into()],
                ..plan()
            };
            let d = MenuDraft {
                cards: vec![draft(title, "chicken")],
            };
            !cards_from_draft(d, &p, AgentKind::Claude, &HashSet::new()).is_empty()
        };
        let never_use = [
            ("tomato", "Chicken with Roasted Tomatoes"),
            ("tomatoes", "Tomato Basil Chicken"),
            ("jalapeno", "Jalapeño Lime Chicken"),
            ("jalapeño", "Jalapeno Lime Chicken"),
            ("jalapeno", "Jalapen\u{303}o Lime Chicken"),
            ("anchovy", "Chicken with Anchovies"),
            ("No mushrooms", "Creamy Mushroom Chicken"),
            ("mushroom", "Chicken and Garlic Mushrooms"),
        ];
        let got_through: Vec<_> = never_use
            .iter()
            .filter(|(a, t)| on_the_menu(a, t))
            .collect();
        assert!(got_through.is_empty(), "not caught: {got_through:?}");
        assert!(on_the_menu("egg", "Eggplant Chicken Bake"));
        assert!(on_the_menu("ham", "Graham Cracker Chicken"));
        assert!(on_the_menu("no", "Chicken Tacos"));
    }

    fn card_of(title: &str, minutes: u32, calories: u32, prefs: &[Preference]) -> RecipeCard {
        let mut d = draft(title, "chicken");
        d.total_minutes = minutes;
        d.calories = calories;
        d.preferences = prefs.to_vec();
        let draft = MenuDraft { cards: vec![d] };
        let mut cards = cards_from_draft(draft, &plan(), AgentKind::Claude, &HashSet::new());
        cards.remove(0)
    }

    #[test]
    fn one_label_per_card_first_match_wins() {
        let slow_heavy = card_of("Braised Short Ribs", 90, 900, &[]);
        assert_eq!(card_label(&slow_heavy, false), None);
        assert_eq!(slow_heavy.label, None, "stored cards carry the same label");
        assert_eq!(card_label(&slow_heavy, true), Some(CardLabel::CookedBefore));

        let quick = card_of("Garlic Shrimp", 20, 500, &[Preference::HighProtein]);
        assert_eq!(quick.label, Some(CardLabel::Quick));
        assert_eq!(card_label(&quick, true), Some(CardLabel::CookedBefore));

        let protein = card_of("Steak Bowl", 40, 500, &[Preference::HighProtein]);
        assert_eq!(card_label(&protein, false), Some(CardLabel::HighProtein));
        let light = card_of("Lentil Soup", 40, 650, &[]);
        assert_eq!(card_label(&light, false), Some(CardLabel::Light));
        // Unknown minutes or calories say nothing.
        assert_eq!(card_label(&card_of("Mystery Stew", 0, 0, &[]), false), None);

        let video = RecipeCard {
            origin: Origin::VideoImport {
                agent: AgentKind::Claude,
                source_url: "https://example.com/v".into(),
            },
            ..quick.clone()
        };
        assert_eq!(card_label(&video, false), Some(CardLabel::FromVideo));
    }

    #[test]
    fn pick_for_me_takes_the_plans_preferences_in_order_then_any_card() {
        let cards = vec![
            card_of("A", 40, 700, &[Preference::Veggie]),
            card_of("B", 40, 700, &[Preference::QuickAndEasy]),
            card_of("C", 40, 700, &[]),
            card_of(
                "D",
                40,
                700,
                &[Preference::MeatAndVeggies, Preference::QuickAndEasy],
            ),
        ];
        let ids: Vec<&str> = cards.iter().map(|c| c.id.as_str()).collect();
        let order = suggested_picks(
            &cards,
            &[Preference::MeatAndVeggies, Preference::QuickAndEasy],
            false,
        );
        assert_eq!(order, [ids[3], ids[1], ids[0], ids[2]]);
        // No preferences: display order.
        assert_eq!(suggested_picks(&cards, &[], false), ids);
    }

    #[test]
    fn the_prompts_carry_diet_likes_and_dislikes() {
        let p = Plan {
            diet: Some(Diet::Pescatarian),
            tastes: Tastes {
                likes: vec![
                    Taste::Cuisine(Cuisine::Thai),
                    Taste::DishType(DishType::Bowls),
                    Taste::Cuisine(Cuisine::Italian),
                ],
                dislikes: vec![Taste::Protein(Protein::Shellfish)],
            },
            ..plan()
        };
        let m = menu_prompt(&p, 9);
        assert!(m.contains("- Diet: pescatarian"));
        assert!(m.contains("the person is pescatarian: fish, seafood"));
        assert!(m.contains("Favour what they like: cuisines: Thai, Italian; dish types: bowls."));
        assert!(m.contains("Never serve what they dislike: proteins: shellfish."));
        let card = card_of("Lemon Herb Cod", 30, 600, &[]);
        let s = swap_prompt(&p, &card, std::slice::from_ref(&card));
        assert!(s.contains("the person is pescatarian"));
        assert!(s.contains("Never serve what they dislike: proteins: shellfish."));
        assert!(!s.contains("{{"));

        // Nothing said: the prompt says so.
        let m = menu_prompt(&plan(), 9);
        assert!(m.contains("- Diet: not said"));
        assert!(m.contains("hasn't named a diet"));
        assert!(m.contains("Favour what they like: nothing in particular."));
        assert!(m.contains("Never serve what they dislike: nothing."));
    }

    #[test]
    fn a_card_breaking_the_dislikes_or_the_diet_names_the_problem() {
        let mut p = Plan {
            tastes: Tastes {
                likes: vec![],
                dislikes: vec![
                    Taste::Protein(Protein::Fish),
                    Taste::DishType(DishType::Curries),
                    Taste::Cuisine(Cuisine::Korean),
                ],
            },
            ..plan()
        };
        let mut salmon = card_of("Seared Salmon Rice Bowl", 30, 600, &[]);
        salmon.main_protein = "salmon".into();
        assert_eq!(card_problems(&salmon, &p).len(), 1);
        assert!(card_problems(&salmon, &p)[0].contains("serves fish, which the person dislikes"));
        assert_eq!(
            card_problems(&card_of("Chickpea Curry", 30, 600, &[]), &p).len(),
            1
        );
        assert_eq!(
            card_problems(&card_of("Korean Beef Bowl", 30, 600, &[]), &p).len(),
            1
        );
        assert!(card_problems(&card_of("Chicken Tacos", 30, 600, &[]), &p).is_empty());

        // A vegetarian Plan: a meat card breaks it, a chickpea one does not.
        p.diet = Some(Diet::Vegetarian);
        let chicken = card_of("Chicken Tacos", 30, 600, &[]);
        assert!(card_problems(&chicken, &p)[0].contains("which a vegetarian plan never has"));
        let mut beans = card_of("Black Bean Tacos", 30, 600, &[]);
        beans.main_protein = "black beans".into();
        assert!(card_problems(&beans, &p).is_empty());
        // Salmon is disliked and outside the diet: named once.
        assert_eq!(card_problems(&salmon, &p).len(), 1);
    }

    #[test]
    fn whole_words_only() {
        assert!(has_word("pork chops", "pork"));
        assert!(has_word("garlic mushrooms", "mushroom"));
        assert!(!has_word("porkless stew", "pork"));
        assert!(has_word("pan seared sea bass", "sea bass"));
    }
}
