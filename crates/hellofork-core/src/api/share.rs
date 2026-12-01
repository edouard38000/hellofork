//! Share and print (ticket #109): the Recipe text behind "Copy recipe" and "Share…". The work is in
//! [`crate::recipes::text`]; the clipboard and the share sheet are the desktop shell's plugins, reached by the
//! front end, so nothing leaves the computer from here.

use super::Core;
use crate::error::Result;
use crate::recipes;
use crate::types::*;

impl Core {
    /// `recipe.shareText`: The Recipe text for `people` (2, 3, 4 or 6): title, servings, ingredients scaled to
    /// the servings, steps. Copy and Share both use it, so they carry the same words.
    pub async fn recipe_share_text(&self, id: RecipeId, people: u8) -> Result<String> {
        let scaled = self.scale_recipe(id, people).await?;
        Ok(recipes::recipe_text(&scaled))
    }
}
