-- Ordered weeks (ticket #112): the weeks whose Order the person says they placed on Instacart, and when they said
-- so. HelloFork can't see Instacart's checkout, so only the person sets this ("Did you place this order?" or "Mark
-- as ordered"); undoing the mark deletes the row.
CREATE TABLE ordered_weeks (
    week       TEXT PRIMARY KEY,
    marked_at  TEXT NOT NULL
);
