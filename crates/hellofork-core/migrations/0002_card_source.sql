-- Who put each card on its week's Menu (ticket #34): `agent` for cards the Agent wrote for that Menu, `person`
-- for cards the person brought there (Past weeks' "Cook again", Video import). Writing a new Menu replaces only
-- the `agent` cards; the `person` cards stay, with their picks.
ALTER TABLE menu_cards ADD COLUMN source TEXT NOT NULL DEFAULT 'agent'
    CHECK (source IN ('agent', 'person'));

-- Cards already imported from a video came from the person. (A card brought back from Past weeks before this
-- migration can't be told apart from the Agent's and stays `agent`.)
UPDATE menu_cards SET source = 'person' WHERE json_extract(body, '$.origin.kind') = 'video_import';
