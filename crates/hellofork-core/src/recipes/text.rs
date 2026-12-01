//! The Recipe text (ticket #109): the clean plain-text version of a Recipe that "Copy recipe" puts on the clipboard
//! and "Share…" hands to the OS share sheet. One function, so Copy and Share always carry the same words:
//!
//! ```text
//! Honey Garlic Chicken
//! with Roasted Broccoli & Jasmine Rice
//!
//! Serves 2
//!
//! Ingredients
//! - 12 oz Boneless skinless chicken breasts
//! - 3 cloves Garlic, minced
//!
//! Pantry items
//! - 2 tbsp Olive oil
//! - Salt, to taste
//!
//! Steps
//! 1. Prep the aromatics
//! Wash and dry the produce. Mince the garlic.
//! ```
//!
//! Amounts are the ones [`super::scale_recipe`] gives for the servings, written as the Box writes them
//! ([`crate::shopping::amount_label`]); step text is the scaled text without the Agent's `**bold**` marks. The
//! front end's test fake answers the shared cases in `src/data/fixtures/recipe-text-cases.json`, which
//! `tests/it/recipe_text.rs` checks against this function.

use crate::shopping::amount_label;
use crate::types::{Ingredient, ScaledRecipe, Unit};

/// The Recipe text for a Recipe already scaled for its servings.
pub fn recipe_text(scaled: &ScaledRecipe) -> String {
    let draft = &scaled.recipe.draft;
    let mut out = String::new();
    out.push_str(draft.title.trim());
    out.push('\n');
    if !draft.subtitle.trim().is_empty() {
        out.push_str(draft.subtitle.trim());
        out.push('\n');
    }
    out.push_str(&format!("\nServes {}\n", scaled.people));

    let (pantry, in_box): (Vec<&Ingredient>, Vec<&Ingredient>) =
        draft.ingredients.iter().partition(|i| i.pantry);
    for (heading, list) in [("Ingredients", in_box), ("Pantry items", pantry)] {
        if list.is_empty() {
            continue;
        }
        out.push_str(&format!("\n{heading}\n"));
        for ing in list {
            out.push_str("- ");
            out.push_str(&ingredient_line(ing));
            out.push('\n');
        }
    }

    if !draft.steps.is_empty() {
        out.push_str("\nSteps\n");
        for (n, step) in draft.steps.iter().enumerate() {
            if n > 0 {
                out.push('\n');
            }
            let text = step.text.replace("**", "");
            match step
                .title
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
            {
                Some(title) => out.push_str(&format!("{}. {title}\n{}\n", step.index, text.trim())),
                None => out.push_str(&format!("{}. {}\n", step.index, text.trim())),
            }
        }
    }
    out
}

/// "12 oz Boneless skinless chicken breasts", "3 cloves Garlic, minced", "Salt, to taste", "a pinch Nutmeg".
fn ingredient_line(ing: &Ingredient) -> String {
    let name = ing.name.trim();
    let note = ing
        .note
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| format!(", {n}"))
        .unwrap_or_default();
    match (ing.amount, ing.unit) {
        (None, _) | (_, Unit::ToTaste) => format!("{name}, to taste{note}"),
        (Some(a), Unit::Pinch) if a <= 1.0 + 1e-9 => format!("a pinch {name}{note}"),
        (Some(a), unit) => format!("{} {name}{note}", amount_label(a, unit)),
    }
}
