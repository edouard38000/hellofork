//! Demo mode (ticket #94): try HelloFork end to end without a signed-in Agent.
//!
//! [`AgentKind::Demo`] is an Agent kind with no CLI. Where a real Agent would be asked to write a Menu, swap a card
//! or write a Recipe, the core answers from the demo recipe set bundled with the app (`demo/recipes.json`, written
//! for HelloFork) instead. Each answer is the same JSON a real Agent returns ([`MenuDraft`], [`RecipeDraft`]): it is
//! validated against the same JSON Schema ([`answer`]) and then goes through the same checks as an Agent's
//! (`menu::cards_from_draft`, `menu::card_problems`, `recipes::check_draft`). No process is ever spawned for Demo
//! ([`super::AgentRunner::binary`] refuses it) and nothing goes to the network.
//!
//! The picks are deterministic: the recipes that fit the Plan (diet, dislikes and avoid-lists, by those same
//! checks), ranked by how well they match its preferences (the first one weighs most) and liked tastes, ties in
//! the set's order ([`ranked`]). A Menu takes the first ones ([`menu`]); a swap takes the next unused one after the
//! furthest-ranked card on the Menu, wrapping round ([`swap`]).
//!
//! No Instacart in Demo: the reach check says list only ([`reach`]) and Order is the Store list.

use std::collections::HashSet;
use std::sync::LazyLock;

use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::now_rfc3339;
use super::runner::{RunOutput, check, schema_of};
use crate::error::{CoreError, ErrorCode, Result};
use crate::menu::{card_problems, cards_from_draft, has_word, norm};
use crate::recipes::{card_calories, check_draft};
use crate::types::*;

/// The demo recipe set, bundled with the app. Every recipe is written for 2 servings.
static RECIPES: LazyLock<Vec<RecipeDraft>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../demo/recipes.json"))
        .expect("demo/recipes.json is a list of Recipe drafts (checked by the demo tests)")
});

/// Every demo recipe, in the set's order.
pub fn recipes() -> &'static [RecipeDraft] {
    &RECIPES
}

/// What a real Agent would need for this: said whenever Demo is asked for something only a real Agent does.
pub fn needs_real_agent() -> CoreError {
    CoreError::new(
        ErrorCode::Invalid,
        "Demo mode has no Agent for this. Pick Claude Code, Codex CLI or Gemini CLI in Settings.",
    )
}

/// The Instacart reach check's answer for Demo: list only, never a cart.
pub fn reach() -> ReachCheck {
    ReachCheck {
        agent: AgentKind::Demo,
        reach: InstacartReach::ListOnly,
        detail: "Demo mode doesn't use Instacart: Order gives you a shopping list with one Instacart search \
                 link per item."
            .into(),
        setup: None,
        checked_at: now_rfc3339(),
    }
}

/// A demo recipe's Menu card, as an Agent writes it.
pub fn card_draft(r: &RecipeDraft) -> RecipeCardDraft {
    RecipeCardDraft {
        title: r.title.clone(),
        subtitle: r.subtitle.clone(),
        total_minutes: r.total_minutes,
        // The calories the recipe page will show: HelloFork's own where its table knows the ingredients (#105).
        calories: card_calories(&{
            let mut d = r.clone();
            crate::nutrition::derive(&mut d);
            d.nutrition
        })
        .unwrap_or_default(),
        difficulty: r.difficulty,
        tags: r.tags.clone(),
        preferences: r.preferences.clone(),
        main_protein: r.main_protein.clone(),
    }
}

/// Whether a demo recipe fits the Plan, by the checks an Agent's answer goes through: its card survives
/// `cards_from_draft` (nothing avoided in its title, subtitle or protein) and `card_problems` (diet, dislikes),
/// and its Recipe passes `check_draft` (allergens and ingredients to avoid).
pub fn fits(r: &RecipeDraft, plan: &Plan) -> bool {
    let draft = MenuDraft {
        cards: vec![card_draft(r)],
    };
    let Some(card) = cards_from_draft(draft, plan, AgentKind::Demo, &HashSet::new())
        .into_iter()
        .next()
    else {
        return false;
    };
    card_problems(&card, plan).is_empty() && check_draft(&mut r.clone(), &card, Some(plan)).is_ok()
}

/// The demo recipes that fit the Plan, best first: each of the Plan's preferences the recipe fits counts (the
/// first preference most), each liked taste it names counts less; ties keep the set's order.
pub fn ranked(plan: &Plan) -> Vec<&'static RecipeDraft> {
    let n = plan.preferences.len();
    let score = |r: &RecipeDraft| -> usize {
        let prefs: usize = plan
            .preferences
            .iter()
            .enumerate()
            .filter(|(_, p)| r.preferences.contains(p))
            .map(|(i, _)| (n - i) * 10)
            .sum();
        let title = norm(&r.title);
        let protein = norm(&r.main_protein);
        let likes = plan
            .tastes
            .likes
            .iter()
            .filter(|t| {
                let text = if matches!(t, Taste::Protein(_)) {
                    &protein
                } else {
                    &title
                };
                t.words().iter().any(|w| has_word(text, w))
            })
            .count();
        prefs + likes * 5
    };
    let mut fitting: Vec<(usize, &RecipeDraft)> = recipes()
        .iter()
        .filter(|r| fits(r, plan))
        .map(|r| (score(r), r))
        .collect();
    // Ticket #107: with the Save money goal, the cheaper half of the fitting recipes (by Price estimate per
    // serving) score like a liked taste, and equal scores go cheapest first. A partial estimate leaves out what it
    // can't price, often the main protein (fish, lamb, tofu), so it ranks like no estimate: last.
    if plan.goals.contains(&Goal::SaveMoney) {
        let price = |r: &RecipeDraft| {
            crate::prices::recipe_estimate(r)
                .filter(|e| !e.partial)
                .map_or(f64::INFINITY, |e| e.per_serving_usd)
        };
        let mut prices: Vec<f64> = fitting.iter().map(|(_, r)| price(r)).collect();
        prices.sort_by(f64::total_cmp);
        if let Some(median) = prices.get(prices.len().saturating_sub(1) / 2).copied() {
            for (score, r) in &mut fitting {
                if price(r) <= median && median.is_finite() {
                    *score += 5;
                }
            }
        }
        fitting.sort_by(|(_, a), (_, b)| price(a).total_cmp(&price(b)));
    }
    // A stable sort: equal scores keep the order above.
    fitting.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    fitting.into_iter().map(|(_, r)| r).collect()
}

/// How many demo recipes fit the Plan.
pub fn fitting_count(plan: &Plan) -> usize {
    recipes().iter().filter(|r| fits(r, plan)).count()
}

/// The Menu answer: the first `count` ranked recipes whose title isn't `taken` (cards the person already brought).
pub fn menu(plan: &Plan, count: usize, taken: &HashSet<String>) -> MenuDraft {
    MenuDraft {
        cards: ranked(plan)
            .into_iter()
            .filter(|r| !taken.contains(&norm(&r.title)))
            .take(count)
            .map(card_draft)
            .collect(),
    }
}

/// The swap answer: the next ranked recipe after the furthest-ranked card on the Menu (`on_menu`: the week's
/// cards' titles) or the card going out, that isn't on the Menu, wrapping round to the start; none when every
/// fitting recipe is on the Menu. Every replacement lands past that furthest card, so a recipe swapped out earlier
/// in the week (always ranked before it) comes back only once every fitting recipe has been shown. Cards that
/// aren't demo recipes (brought from a video) have no rank and don't move the start. `avoid` (dishes rated 1-2
/// stars, ticket #108) is never answered and doesn't move the start either.
pub fn swap(
    plan: &Plan,
    old: &RecipeCard,
    on_menu: &HashSet<String>,
    avoid: &HashSet<String>,
) -> MenuDraft {
    let list = ranked(plan);
    let out = norm(&old.title);
    let start = list
        .iter()
        .rposition(|r| {
            let t = norm(&r.title);
            t == out || on_menu.contains(&t)
        })
        .map_or(0, |i| i + 1);
    let next = (0..list.len())
        .map(|k| list[(start + k) % list.len()])
        .find(|r| {
            let t = norm(&r.title);
            t != out && !on_menu.contains(&t) && !avoid.contains(&t)
        });
    MenuDraft {
        cards: next.map(card_draft).into_iter().collect(),
    }
}

/// The Recipe answer for a card: the demo recipe with its title. A card that isn't a demo recipe (written by a real
/// Agent before switching to Demo) has none.
pub fn recipe(card: &RecipeCard) -> Result<RecipeDraft> {
    let title = norm(&card.title);
    recipes()
        .iter()
        .find(|r| norm(&r.title) == title)
        .cloned()
        .ok_or_else(|| {
            CoreError::new(
                ErrorCode::Invalid,
                format!(
                    "The demo has no recipe for {}. Pick a real Agent in Settings to write it.",
                    card.title
                ),
            )
        })
}

/// Demo's answer as an Agent run's: the JSON text a real Agent would print, validated against `T`'s JSON Schema
/// (the runner's own check), then parsed. The [`RunOutput`] is what [`super::AgentRunner::run_json`] returns.
pub fn answer<T: Serialize + DeserializeOwned + JsonSchema>(value: &T) -> Result<(T, RunOutput)> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| CoreError::internal(format!("demo answer: {e}")))?;
    let checked = check(&text, &schema_of::<T>()).map_err(|e| {
        CoreError::new(
            ErrorCode::AgentFailed,
            format!("The demo answer didn't match: {e}"),
        )
    })?;
    let typed = serde_json::from_value(checked.clone())
        .map_err(|e| CoreError::internal(format!("demo answer: {e}")))?;
    Ok((
        typed,
        RunOutput {
            value: checked,
            text,
            tools: Vec::new(),
            mcp_servers: Vec::new(),
            attempts: 1,
        },
    ))
}
