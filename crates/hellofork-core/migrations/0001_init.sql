-- HelloFork's local store (ticket #3), lifted from the earlier recipe-video project's SQLite repo: contract types live in JSON
-- columns (`body`, the contract's camelCase JSON); ids, weeks and sort keys are columns.

-- The Plan: one row.
CREATE TABLE plan (
    id    INTEGER PRIMARY KEY CHECK (id = 1),
    body  TEXT NOT NULL
);

-- Settings: one row. The Pexels key is kept apart from the body and never returned in Settings.
CREATE TABLE settings (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    body        TEXT NOT NULL,
    pexels_key  TEXT
);

-- Full Recipes (written by the Agent or read from a video), shared by every week they appear in.
CREATE TABLE recipes (
    id          TEXT PRIMARY KEY,
    created_at  TEXT NOT NULL,
    body        TEXT NOT NULL
);

-- One row per week that has (or had) a Menu. `week` is an ISO week id ("2026-W49").
CREATE TABLE menus (
    week        TEXT PRIMARY KEY,
    -- MenuStatus: empty | writing | ready | failed.
    status      TEXT NOT NULL,
    -- The job writing this Menu, while it runs.
    job_id      TEXT,
    updated_at  TEXT NOT NULL
);

-- A week's cards, in display order. `body` is the RecipeCard without its week-specific `cooked` mark.
CREATE TABLE menu_cards (
    week        TEXT NOT NULL REFERENCES menus (week) ON DELETE CASCADE,
    recipe_id   TEXT NOT NULL,
    position    INTEGER NOT NULL,
    cooked      INTEGER NOT NULL DEFAULT 0,
    body        TEXT NOT NULL,
    PRIMARY KEY (week, recipe_id)
);

-- A week's picks, in the order picked.
CREATE TABLE picks (
    week        TEXT NOT NULL,
    recipe_id   TEXT NOT NULL,
    position    INTEGER NOT NULL,
    PRIMARY KEY (week, recipe_id)
);

-- A week's Box (Pantry moves, checklist ticks), once built.
CREATE TABLE boxes (
    week        TEXT PRIMARY KEY,
    body        TEXT NOT NULL
);

-- What each Order did (OrderResult).
CREATE TABLE orders (
    id           TEXT PRIMARY KEY,
    week         TEXT NOT NULL,
    finished_at  TEXT NOT NULL,
    body         TEXT NOT NULL
);

CREATE INDEX orders_by_week ON orders (week, finished_at);

-- Long-running jobs (Menu, Recipe, swap, Video import, Order).
CREATE TABLE jobs (
    id          TEXT PRIMARY KEY,
    kind        TEXT NOT NULL,
    status      TEXT NOT NULL,
    week        TEXT,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    body        TEXT NOT NULL
);
