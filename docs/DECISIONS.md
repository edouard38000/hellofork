# Decision log

One entry per decision. Each has the decision, why, and the trade-off we accepted. Status is Accepted or Proposed.
Appended by the orchestrator during `grill-with-docs` and `to-spec`.

## ADR-001 Web app, Vite + React + TypeScript, minimal server only for secret keys
Status: Superseded by ADR-003 (HelloFork is a desktop app)
Decision: the app is a web app (Vite + React + TypeScript, pnpm). A minimal server (Vite middleware or a tiny
server) exists only where a service's key must stay server-side, and only proxies those calls.
Why: fast parallel build; a browser app is the stated exception to the Rust-first rule.
Trade-off: no full backend; webhooks, databases and accounts beyond the demo are listed as next steps in
`docs/BUILD-ON-TOP.md`.

## ADR-002 Adapters to real services, test mode by default; fakes for tests only
Status: Accepted
Decision: every outside service sits behind a typed interface in `src/adapters/<service>/` (types in
`src/contract.ts`). The default implementation is the real service in its test / sandbox mode; live mode only when
`VITE_<SERVICE>_MODE=live`. A test-only fake per adapter keeps automated tests offline; the demo never uses it.
Why: Edouard (2026-11-19): build a functional demo, not one on fake data. Test mode keeps it free and away from real
customers, and viewers get foundations that already work.
Trade-off: the demo needs accounts and test keys in `.env`, and depends on each sandbox being up on camera.

## ADR-003 HelloFork is a desktop app (Tauri) that runs the person's own agent
Status: Accepted
Decision: HelloFork ships as a Tauri 2 desktop app for macOS and Windows: a Rust shell (the Rust-first rule) around the
Vite + React + TypeScript screens. It runs the agent command line the person already installed and signed in to
(Claude Code, Codex CLI or Gemini CLI) as a subprocess; the agent writes the recipes and, where it can reach Instacart,
fills the cart. The app never shows an agent login and never reads, stores or passes on agent credentials ("an end user
signing in to the unmodified Claude Code binary with their own subscription" is what Anthropic's terms allow).
Why: a standalone app feels like a real meal-kit app copy, which sells the video ("I rebuilt the meal-kit service for free and I'm
giving it to you"); no API keys and no server costs for us.
Trade-off: needs a paid plan of one of those agents (Claude Code isn't on Claude Free) and a computer; phones get the
Wi-Fi phone companion, not their own app. Considered: an MCP App inside Claude (every plan, phones; kept as the
version after v1, sharing the same core) and a phone web app (can't run the agent without our key or breaking terms).

## ADR-004 Every agent works, Claude first for Instacart
Status: Accepted
Decision: onboarding asks which agent the person uses and checks whether it can reach Instacart. Claude Code with the
claude.ai Instacart connector gets the full cart fill (verified 2026-11-30). Any agent that can't reach Instacart gets
Order as a store list with one Instacart search link per item. Codex CLI and Gemini CLI are tested during the build.
Why: Edouard (2026-11-30): "it needs to plug with any agents that people are using, not only Claude"; Instacart's
connector is only verified in Claude Code's command line.
Trade-off: a non-Claude agent may give a weaker Order step.

## ADR-005 No meal-kit service content; recipes written by the person's agent
Status: Accepted
Decision: HelloFork copies a meal-kit service's flow, layout and data shape only. No meal-kit service recipes, photos, logo,
fonts, prices or name in the product. Recipes are written by the person's agent to match their Plan, in a meal-kit service's
recipe shape; dish pictures are drawn by HelloFork (ADR-007; until ticket #104, photos from Pexels or Openverse).
Why: a meal-kit service's Terms of Use forbid scraping and reuse; the name is theirs.
Trade-off: recipe quality depends on the person's agent; a drawn picture shows the dish's ingredients, not the dish.

## ADR-006 Reuse before building: the earlier recipe-video project first
Status: Accepted
Decision: HelloFork lifts the earlier recipe-video project's code (recipe model, scaling, video ingest, screens) and the earlier shopping tool's Cart Fill
rules before writing anything new, plus the open-source picks in `docs/research/prior-art.md`. The source repos stay
untouched: code is copied in, with its origin noted in the PR.
Why: Edouard (2026-11-30): "write the least code possible from what we already have".
Trade-off: lifted code carries Albert Heijn and Belgian assumptions that tickets must strip.

## ADR-007 Drawn dish pictures and bundled ingredient icons, no photo search
Status: Accepted
Decision: Every Dish picture is drawn as an SVG from the Recipe's own title, subtitle and main protein: the core
(`crates/hellofork-core/src/pictures.rs`) picks up to four food icons, a background and an accent colour, and a turn,
all from a hash of those words, and sends that as `DishPicture`; the screens draw it. Every icon on a dish is a food its words name (or, when they name none, its heaviest
non-Pantry ingredients); lookalike icons (zucchini drawn as a cucumber) never go on a dish. Ingredients get an icon from
the same table, or a generic jar. The icons are 73 Noto Emoji SVGs (Apache-2.0), bundled in `src/assets/icons/`
with their licence, plus tofu and tempeh, which no licence-compatible emoji set draws, drawn for HelloFork in Noto's style (ticket #141; they
had shown as beans). The Pexels and Openverse photo search, the Pexels key and the "Dish photos" setting are gone.
Ticket #140 removed what was left: the Phone companion's `/files/photos` route, `Transport.fileUrl`, Tauri's asset
protocol, and the window CSP's `img-src` is now `'self' data: https:` (bundled icons, Vite's inlined small assets,
and HTTPS Store logos from Instacart, the one remote image the app shows); `media-src` is `'self'`.
Why: ticket #104 (spec #103): stock photos often showed another dish (HK-14), needed the network, and a busy photo
made the quick view's title hard to read. Noto Emoji has the widest food set under a licence that allows bundling;
OpenMoji (CC BY-SA, share-alike), Twemoji (CC BY, mixed licences on its forks) and Fluent Emoji (MIT, larger files)
were looked at.
Trade-off: a picture shows the dish's main ingredients, not the cooked dish; a food the table doesn't know gets the
generic jar until the table learns it.

## ADR-008 Salt to taste counts a quarter teaspoon per serving
Status: Accepted
Decision: A salt line with no amount ("Salt, to taste", "Kosher salt & pepper") adds ¼ tsp of table salt per serving
to HelloFork's Nutrition (about 581 mg sodium with USDA's table-salt row, FDC 173468), once per Recipe
(`crates/hellofork-core/src/nutrition/mod.rs`, `SALT_TO_TASTE_TSP`). The Recipe says so (`saltAssumed`) and the
Recipe page's sodium figure reads "Includes ¼ tsp salt (to taste)".
Why: ticket #125: counting it as 0 mg gave Lower sodium to dishes that are salted at the stove. A quarter teaspoon is
a light seasoning (FDA: a teaspoon of salt has about 2,300 mg sodium), under the 766 mg Lower sodium line on its own, so the badge
still goes to a lightly salted dish and not to one already salty from its other ingredients.
Trade-off: a cook who salts heavily eats more than this; one who skips salt eats less. The Agent's sodium figure
(used when the table can't work sodium out) is left as the Agent gave it. A measured salt line counts its own amount
on top of the default when the Recipe also salts to taste.

## ADR-009 Price estimates from bundled public prices, never from Instacart
Status: Accepted
Decision: Every price HelloFork shows is a Price estimate the core works out from a bundled table of public US
average retail prices (BLS Average Price Data, USDA ERS Fruit and Vegetable Prices, `crates/hellofork-core/data/PRICES.md`),
with Grocy's formula (amount used × price per unit, after unit conversion). A serving prorates its non-Pantry
ingredients; the Box counts whole packages of its Order lines. Every figure says "estimate" ("partial estimate" when
something in it has no public price), and every screen showing one also says "Instacart shows the real total". The
Save money goal ranks fully priced recipes cheapest first, then partial estimates, then recipes with none. No premium
surcharges or sold-out recipes (PARITY a parity row, a parity row).
Why: ticket #107 (spec #103): the Agent can't see Instacart's search prices and its developer platform returns none;
HelloFork never checks out or pays (ADR-003, ADR-004), and a paid price API is out of the question.
Trade-off: a national average, not the person's Store; fish, oils, spices and sauces have no public price, so many
recipes show a partial estimate, and a partial figure can look far too low (salmon without the salmon). A serving
prorates while the Box buys whole packages, so a Box's per-serving figure runs above its recipes'; an ingredient with no
amount (to taste) adds nothing to a serving but one package to the Box. A card gets its estimate once its Recipe is
written, so Save money reorders a real Agent's Menu only among cards with one.

## ADR-010 SQLite saves with synchronous NORMAL
Status: Accepted
Decision: The database opens in WAL mode with `synchronous = NORMAL` instead of sqlx's default FULL.
Why: with FULL every commit waits for an fsync while it holds the write lock, so on a loaded machine another writer
can wait out the 30 s busy timeout ("database is locked", main CI run 46690895495, see #146). NORMAL is SQLite's
recommended setting with WAL: commits no longer fsync, the lock is held briefly. Edouard chose it on 2026-12-01.
Trade-off: the database stays consistent, but the last commits before a power loss or OS crash can be lost (not an
app crash). HelloFork keeps a person's Menus, Recipes and settings locally, so losing a few seconds of changes in
that rare case is acceptable.

<!--
## ADR-NNN <title>
Status: Accepted | Proposed
Decision:
Why:
Trade-off:
-->
