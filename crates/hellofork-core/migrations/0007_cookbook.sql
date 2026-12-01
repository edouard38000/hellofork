-- The Cookbook and Ratings (ticket #108), on this computer only. Two small tables shaped after Mealie's
-- user-to-recipe table (the schema idea only; Mealie is AGPL, nothing of its code is used).
--
-- saved_recipes: the Recipes in the Cookbook and how each got there: the person saved it ('saved') or it came
-- from a Video import ('imported'). Unsaving deletes the row. No foreign key: a card can be saved before its full
-- Recipe is written.
CREATE TABLE saved_recipes (
    recipe_id  TEXT PRIMARY KEY,
    source     TEXT NOT NULL CHECK (source IN ('saved', 'imported')),
    saved_at   TEXT NOT NULL
);

-- recipe_ratings: the person's 1-5 stars for a Recipe, the latest one kept.
CREATE TABLE recipe_ratings (
    recipe_id  TEXT PRIMARY KEY,
    stars      INTEGER NOT NULL CHECK (stars BETWEEN 1 AND 5),
    rated_at   TEXT NOT NULL
);

-- Every Video import made before the Cookbook lands in it too.
INSERT OR IGNORE INTO saved_recipes (recipe_id, source, saved_at)
SELECT id, 'imported', created_at FROM recipes WHERE json_extract(body, '$.origin.kind') = 'video_import';
