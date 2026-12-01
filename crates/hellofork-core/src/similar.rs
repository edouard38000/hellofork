//! Similar recipes (ticket #110): the Recipe page's "Similar recipes" row. Up to [`MAX_SIMILAR`] Recipes the person
//! already has (every written Recipe: past Menus, the Cookbook, this week), ranked by a hand-rolled weighted score.
//! No Agent runs and nothing is written to fill the row; a Recipe rated [`crate::cookbook::LOW_STARS`] or less never shows.
//!
//! The score (spec #103, "Similar recipes"; no crate needed at a few hundred Recipes):
//! - Jaccard over the main ingredients: every ingredient that isn't a Pantry item (the Agent's flag, the built-in
//!   Staples or the person's own), compared by the Box's name key ([`normalise_name`]);
//! - the same main protein;
//! - a shared dish type ("stir fry", "tacos", "soup"...), read from the title, and a shared cuisine ("thai",
//!   "mexican"...), read from the title, headline and tags;
//! - Jaccard over the display tags, and how close the cook times are.
//!
//! A Recipe only counts when it has a real link to this one ([`MIN_LINK`]): enough shared ingredients, or the same
//! protein, dish type or cuisine. Tags and cook time alone only order the ones that do.

use std::collections::HashSet;

use crate::cookbook::Ratings;
use crate::error::{CoreError, ErrorCode, Result};
use crate::menu::{card_label, norm};
use crate::shopping::normalise_name;
use crate::shopping::staples::{staple_of, staple_set};
use crate::store::Store;
use crate::types::*;
use crate::video::card_for;

/// The row shows at most this many Recipes.
pub const MAX_SIMILAR: usize = 8;

const W_INGREDIENTS: f64 = 0.40;
const W_PROTEIN: f64 = 0.20;
const W_DISH: f64 = 0.15;
const W_CUISINE: f64 = 0.10;
const W_TAGS: f64 = 0.10;
const W_TIME: f64 = 0.05;
/// Cook times this many minutes apart (or more) count as not close at all.
const TIME_SPAN: f64 = 30.0;
/// The least ingredient, protein, dish-type and cuisine score a Recipe needs to be similar at all: one shared
/// protein, dish type or cuisine is enough, or about one main ingredient in eight shared.
const MIN_LINK: f64 = 0.05;

/// Dish types, as [`norm`]ed words; a multi-word one matches as a phrase.
const DISH_TYPES: &[&str] = &[
    "stir fry",
    "taco",
    "burrito",
    "quesadilla",
    "fajita",
    "enchilada",
    "bowl",
    "soup",
    "stew",
    "chili",
    "curry",
    "salad",
    "pasta",
    "spaghetti",
    "penne",
    "linguine",
    "rigatoni",
    "orzo",
    "risotto",
    "noodle",
    "ramen",
    "lo mein",
    "pad thai",
    "fried rice",
    "burger",
    "sandwich",
    "wrap",
    "flatbread",
    "pizza",
    "skillet",
    "sheet pan",
    "meatball",
    "kofta",
    "kebab",
    "skewer",
    "casserole",
    "bake",
    "gnocchi",
    "lettuce cup",
    "frittata",
];

/// Cuisines, as [`norm`]ed words.
const CUISINES: &[&str] = &[
    "thai",
    "korean",
    "japanese",
    "teriyaki",
    "miso",
    "chinese",
    "vietnamese",
    "indian",
    "tikka",
    "mexican",
    "tex mex",
    "southwest",
    "cajun",
    "creole",
    "italian",
    "tuscan",
    "greek",
    "mediterranean",
    "middle eastern",
    "moroccan",
    "turkish",
    "french",
    "spanish",
    "caribbean",
    "jamaican",
    "hawaiian",
    "bbq",
    "barbecue",
];

/// What the score reads from one Recipe.
struct Features {
    /// [`norm`]ed title, to leave out other copies of the same dish.
    title: String,
    ingredients: HashSet<String>,
    protein: String,
    dishes: HashSet<&'static str>,
    cuisines: HashSet<&'static str>,
    tags: HashSet<String>,
    minutes: u32,
}

impl Features {
    fn of(draft: &RecipeDraft, staples: &HashSet<String>) -> Self {
        let ingredients = draft
            .ingredients
            .iter()
            .filter(|i| !i.pantry && staple_of(&i.name, staples).is_none())
            .map(|i| normalise_name(&i.name))
            .filter(|k| !k.is_empty())
            .collect();
        // Cuisines from the title, headline and tags; dish types from the title only, since the headline names
        // the sides ("with Parmesan Orzo" doesn't make a salmon an orzo dish).
        let everything = padded(&format!(
            "{} {} {}",
            draft.title,
            draft.subtitle,
            draft.tags.join(" ")
        ));
        let title = padded(&draft.title);
        Self {
            title: norm(&draft.title),
            ingredients,
            protein: normalise_name(&draft.main_protein),
            dishes: found_in(&title, DISH_TYPES),
            cuisines: found_in(&everything, CUISINES),
            tags: draft.tags.iter().map(|t| norm(t)).collect(),
            minutes: draft.total_minutes,
        }
    }
}

/// `text` [`norm`]ed, with a space at each end, for whole-word matching.
fn padded(text: &str) -> String {
    format!(" {} ", norm(text))
}

/// The words of `list` that `words` ([`padded`]) holds as whole words, singular or plural ("taco", "tacos",
/// "curries", "sandwiches", "stir fries").
fn found_in(words: &str, list: &'static [&'static str]) -> HashSet<&'static str> {
    list.iter()
        .copied()
        .filter(|w| {
            let mut forms = vec![format!(" {w} "), format!(" {w}s "), format!(" {w}es ")];
            if let Some(stem) = w.strip_suffix('y') {
                forms.push(format!(" {stem}ies "));
            }
            forms.iter().any(|f| words.contains(f.as_str()))
        })
        .collect()
}

fn jaccard<T: Eq + std::hash::Hash>(a: &HashSet<T>, b: &HashSet<T>) -> f64 {
    let union = a.union(b).count();
    if union == 0 {
        0.0
    } else {
        a.intersection(b).count() as f64 / union as f64
    }
}

fn shares<T: Eq + std::hash::Hash>(a: &HashSet<T>, b: &HashSet<T>) -> f64 {
    if a.is_disjoint(b) { 0.0 } else { 1.0 }
}

/// How similar `b` is to `a`, from 0 to 1, or `None` when nothing but tags and cook time links them.
fn score(a: &Features, b: &Features) -> Option<f64> {
    let protein = !a.protein.is_empty() && a.protein == b.protein;
    let link = W_INGREDIENTS * jaccard(&a.ingredients, &b.ingredients)
        + if protein { W_PROTEIN } else { 0.0 }
        + W_DISH * shares(&a.dishes, &b.dishes)
        + W_CUISINE * shares(&a.cuisines, &b.cuisines);
    if link < MIN_LINK {
        return None;
    }
    let gap = f64::from(a.minutes.abs_diff(b.minutes));
    let time = if a.minutes == 0 || b.minutes == 0 {
        0.0
    } else {
        (1.0 - gap / TIME_SPAN).max(0.0)
    };
    Some(link + W_TAGS * jaccard(&a.tags, &b.tags) + W_TIME * time)
}

/// The "Similar recipes" row for the Recipe `recipe_id`: up to [`MAX_SIMILAR`] cards, most similar first; empty
/// when nothing is similar. Every card is `ready` (its Recipe is written), so it can go on a week straight away.
pub async fn similar(store: &Store, recipe_id: &str) -> Result<Vec<RecipeCard>> {
    let recipe = store.recipe(recipe_id).await?.ok_or_else(|| {
        CoreError::new(
            ErrorCode::NotFound,
            format!("recipe {recipe_id} isn't written yet"),
        )
    })?;
    let staples = staple_set(&store.settings().await?.staples);
    let low = Ratings::of(store).await?.low_keys();
    let this = Features::of(&recipe.draft, &staples);

    // Newest first, so a dish stored twice keeps its newest Recipe.
    let mut seen: HashSet<String> = HashSet::from([this.title.clone()]);
    let mut ranked: Vec<(f64, Recipe)> = Vec::new();
    for other in store.recipes().await? {
        if other.id == recipe.id {
            continue;
        }
        let f = Features::of(&other.draft, &staples);
        if low.contains(&f.title) || !seen.insert(f.title.clone()) {
            continue;
        }
        if let Some(s) = score(&this, &f) {
            ranked.push((s, other));
        }
    }
    // Most similar first; equal scores keep the newest first (the sort is stable).
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    ranked.truncate(MAX_SIMILAR);

    let goals = store.nutrition_goals().await?;
    let mut cards = Vec::with_capacity(ranked.len());
    for (_, other) in ranked {
        let mut card = match store.find_card(&other.id).await? {
            Some((_, card)) => RecipeCard {
                cooked: false,
                recipe_status: RecipeStatus::Ready,
                ..card
            },
            // Built from the written Recipe: the Plan's badges, as a stored card wears them (ticket #142).
            None => RecipeCard {
                badges: crate::goals::plan_badges(&other.draft.nutrition, &goals),
                ..card_for(&other.id, &other.draft, other.origin.clone())
            },
        };
        card.label = card_label(&card, false);
        cards.push(card);
    }
    Ok(cards)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dish_types_and_cuisines_are_read_as_whole_words() {
        let staples = staple_set(&[]);
        let draft = |title: &str, subtitle: &str| {
            let mut d = crate::agent::demo::recipes()[0].clone();
            d.title = title.into();
            d.subtitle = subtitle.into();
            d.tags = vec![];
            d
        };
        let f = Features::of(
            &draft("Thai Basil Chicken Stir-Fry Bowls", "with Jasmine Rice"),
            &staples,
        );
        assert!(f.dishes.contains("stir fry") && f.dishes.contains("bowl"));
        assert!(f.cuisines.contains("thai"));
        // Plurals in -ies and -es, and the headline's sides are no dish type.
        let f = Features::of(
            &draft("Chicken Curries", "with Garlic Sandwiches"),
            &staples,
        );
        assert_eq!(f.dishes, HashSet::from(["curry"]));
        let f = Features::of(&draft("Beef Stir-Fries", "Korean style"), &staples);
        assert!(f.dishes.contains("stir fry") && f.cuisines.contains("korean"));
        // "Bake" isn't read inside "Baked", nor "Thai" inside "Thaime".
        let f = Features::of(&draft("Baked Thaime Eggs", ""), &staples);
        assert!(
            f.dishes.is_empty() && f.cuisines.is_empty(),
            "{:?} {:?}",
            f.dishes,
            f.cuisines
        );
    }
}
