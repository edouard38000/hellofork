-- Ticket #104: dish pictures are drawn, so the Pexels key a person once saved has no use. Forget it; the column
-- stays (SQLite drops columns only by rebuilding the table) and nothing reads it.
UPDATE settings SET pexels_key = NULL;
