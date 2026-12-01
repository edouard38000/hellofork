//! The Cookbook and Ratings (ticket #108): the Recipes the person keeps, on this computer only, and their 1-5 star
//! Ratings. Storage is two small tables (`migrations/0007_cookbook.sql`, [`Store`]'s Cookbook block); this module
//! turns them into the Cookbook screen's entries and into what the Menu writer needs: the rated titles for the
//! Agent's prompt, and the titles it must never put on a new Menu (rated [`LOW_STARS`] or less).

use std::collections::HashSet;

use crate::agent::prompts::RATINGS;
use crate::error::{CoreError, ErrorCode, Result};
use crate::menu::{card_label, norm};
use crate::store::Store;
use crate::types::*;
use crate::video::card_for;

/// A Rating at or under this is a dislike: the core never puts that dish on a new Menu.
pub const LOW_STARS: u8 = 2;
/// A Rating at or over this is a favourite: the Agent is told to write more in its spirit.
pub const HIGH_STARS: u8 = 4;
/// At most this many titles of each kind go into a prompt (the best and the newest first).
const PROMPT_TITLES: usize = 12;

/// The Cookbook screen's entries, newest first. A Recipe with neither a written Recipe nor any card left is skipped.
pub async fn list(store: &Store) -> Result<Vec<CookbookEntry>> {
    let mut out = Vec::new();
    for row in store.cookbook_rows().await? {
        let (Some(source), Some(saved_at)) = (row.source, row.saved_at) else {
            continue;
        };
        let Some(card) = card_of(store, &row.recipe_id).await? else {
            continue;
        };
        out.push(CookbookEntry {
            card,
            source,
            saved_at,
            rating: row.rating,
        });
    }
    Ok(out)
}

/// The card the Cookbook shows for a Recipe: its newest card, cooked mark cleared and `ready` once the Recipe is
/// written, else one built from the written Recipe, else the copy kept with the save (ticket #122: its Menu was
/// written anew or the card swapped out before its Recipe was written); `None` when there is none of those.
async fn card_of(store: &Store, recipe_id: &str) -> Result<Option<RecipeCard>> {
    let recipe = store.recipe(recipe_id).await?;
    let mut card = match (store.find_card(recipe_id).await?, &recipe) {
        (Some((_, card)), _) => RecipeCard {
            cooked: false,
            ..card
        },
        // A card built from the written Recipe wears the Plan's badges, as a stored one does (ticket #142).
        (None, Some(recipe)) => RecipeCard {
            badges: crate::goals::plan_badges(
                &recipe.draft.nutrition,
                &store.nutrition_goals().await?,
            ),
            ..card_for(&recipe.id, &recipe.draft, recipe.origin.clone())
        },
        (None, None) => match store.saved_card(recipe_id).await? {
            // No Menu holds it, so no Recipe write is under way that its status could show.
            Some(card) => RecipeCard {
                cooked: false,
                recipe_status: RecipeStatus::Card,
                ..card
            },
            None => return Ok(None),
        },
    };
    if recipe.is_some() {
        card.recipe_status = RecipeStatus::Ready;
    }
    card.label = card_label(&card, false);
    Ok(Some(card))
}

/// Saves a Recipe (or a card whose Recipe isn't written yet) to the Cookbook, with a copy of its card (ticket
/// #122) so it stays listed whatever later happens to its Menu.
pub async fn save(store: &Store, recipe_id: &str) -> Result<CookbookStatus> {
    exists(store, recipe_id).await?;
    let card = store.find_card(recipe_id).await?.map(|(_, card)| card);
    store
        .save_to_cookbook(recipe_id, CookbookSource::Saved, card.as_ref())
        .await?;
    store.cookbook_status(recipe_id).await
}

/// Rates a Recipe 1 to 5 stars.
pub async fn rate(store: &Store, recipe_id: &str, stars: u8) -> Result<CookbookStatus> {
    exists(store, recipe_id).await?;
    store.rate_recipe(recipe_id, stars).await?;
    store.cookbook_status(recipe_id).await
}

/// A Recipe the person can save or rate: written, on some week's Menu, or kept in the Cookbook as a card.
async fn exists(store: &Store, recipe_id: &str) -> Result<()> {
    if store.recipe(recipe_id).await?.is_some()
        || store.find_card(recipe_id).await?.is_some()
        || store.saved_card(recipe_id).await?.is_some()
    {
        return Ok(());
    }
    Err(CoreError::new(
        ErrorCode::NotFound,
        format!("recipe {recipe_id} not found"),
    ))
}

/// What the person's Ratings tell the Menu writer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ratings {
    /// Titles rated [`HIGH_STARS`] or more, best first.
    pub high: Vec<String>,
    /// Titles rated [`LOW_STARS`] or less, worst first.
    pub low: Vec<String>,
}

impl Ratings {
    /// The person's Ratings, as titles.
    pub async fn of(store: &Store) -> Result<Self> {
        let rated = store.rated_titles().await?;
        let mut seen = HashSet::new();
        let mut high = Vec::new();
        let mut low = Vec::new();
        for (title, stars) in &rated {
            if !seen.insert(norm(title)) {
                continue;
            }
            if *stars >= HIGH_STARS {
                high.push(title.clone());
            }
        }
        // Worst first, newest first among equal stars (`rated` is best first, newest first): the prompt keeps the
        // first `PROMPT_TITLES`.
        let mut lows: Vec<&(String, u8)> = rated.iter().filter(|(_, s)| *s <= LOW_STARS).collect();
        lows.sort_by_key(|(_, s)| *s);
        let mut seen_low = HashSet::new();
        for (title, _) in lows {
            if seen_low.insert(norm(title)) {
                low.push(title.clone());
            }
        }
        // A dish rated both ways (two Recipes with one title) counts as disliked.
        high.retain(|t| !low.iter().any(|l| norm(l) == norm(t)));
        Ok(Self { high, low })
    }

    /// The disliked titles as the Menu writer compares them ([`norm`]): never on a new Menu.
    pub fn low_keys(&self) -> HashSet<String> {
        self.low.iter().map(|t| norm(t)).collect()
    }

    /// `prompt` with the Ratings lines (`prompts/ratings.v1.txt`) after it; `prompt` alone before any Rating.
    pub fn add_to(&self, prompt: String) -> String {
        if self.high.is_empty() && self.low.is_empty() {
            return prompt;
        }
        let list = |titles: &[String]| {
            if titles.is_empty() {
                "none yet".to_string()
            } else {
                titles
                    .iter()
                    .take(PROMPT_TITLES)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; ")
            }
        };
        format!(
            "{prompt}\n\n{}",
            RATINGS.render(&[("high", &list(&self.high)), ("low", &list(&self.low))])
        )
    }
}
