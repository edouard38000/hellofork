-- Ticket #122: a copy of a Cookbook Recipe's card, kept with its save, so a card saved before its Recipe is written
-- stays in the Cookbook (and can still be written) after "Write a new Menu" or a swap removes it from its week.
-- NULL when the Recipe was saved without a card (its written Recipe draws the Cookbook card).
ALTER TABLE saved_recipes ADD COLUMN card TEXT;

-- Saves made before this keep their newest week's card, where one is left.
UPDATE saved_recipes SET card = (
    SELECT body FROM menu_cards WHERE menu_cards.recipe_id = saved_recipes.recipe_id ORDER BY week DESC LIMIT 1
) WHERE card IS NULL;
