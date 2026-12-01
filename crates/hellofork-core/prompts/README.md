# Prompts

Every prompt HelloFork sends to the person's Agent, as plain text files, one per prompt and version:
`<name>.v<N>.txt`. Change a prompt by adding the next version and pointing `src/agent/prompts.rs` at it, so a
run can always say which prompt it used. `{{name}}` marks a value the core fills in (`Prompt::render`).

| File | Used by | What it asks |
|---|---|---|
| `signed_in_check.v1.txt` | `agent.detect`, Claude's reach check | Say ok (proves the CLI runs signed in; Claude's init event lists its tools) |
| `json_only.v1.txt` | every run with a schema | Answer with one JSON document matching the schema |
| `files.v1.txt` | runs with files | The files to read for this task |
| `json_retry.v1.txt` | the one retry | The validation error and the previous answer, answer again |
| `instacart_reach.v1.txt` | `agent.checkInstacart` (Codex, Gemini) | List a few Instacart retailers with your Instacart tool, or say you have none |
| `instacart_retailers.v1.txt` | (superseded by v2) | Asked for an id "exactly as the tool returned it"; the tool returns names only |
| `instacart_retailers.v2.txt` | (superseded by v3) | Asked for retailers delivering to a ZIP code; the claude.ai retailers tool takes no ZIP code, so a ZIP other than the account's address got an empty list |
| `instacart_retailers.v3.txt` | (superseded by v4) | Returned the account address's stores whatever the ZIP code, non-grocers included (B8) |
| `instacart_retailers.v4.txt` | `agent.listStores` | The person's grocery retailers from the retailers tool, which lists the stores for the account's default delivery address (never changed); that address's ZIP code when the tool shows it, so the Store step can say when it isn't the ZIP typed; each retailer's kind, which the core filters to grocers; exact names, the store slug only when the tool returned one |
| `order_cart_check.v1.txt` | `order.start` | View the Store's cart with the cart tool, change nothing, report its items |
| `order_fill.v1.txt` | `order.start` / `order.answer` | One cart call quick-adding the Fill List (emptying it first only on the person's yes); report added, already in the cart, not found and the checkout link; never check out or pay |
| `order_report.v1.txt` | `order.answer` / `order.start` | The fill's report wasn't valid JSON: rewrite it without any tool (the cart is never written twice) |
| `recipe.v1.txt` | (superseded by v2) | Let the Agent write amounts inside the step prose ("the remaining 0.5 tbsp butter"), which stayed at 2 servings when the recipe page scaled |
| `recipe.v2.txt` | (superseded by v3) | The full Recipe for one Menu card, fitting the Plan's avoid-lists, for 2 servings in US units; steps name ingredients without their amounts ("half the butter") |
| `recipe.v3.txt` | (superseded by v4) | As v2, plus a short title for each step ("Cook the rice") and each ingredient's allergens (`contains`), every one of which must also be in the Recipe's `allergens` (a draft breaking that gets one retry with the problem) |
| `recipe.v4.txt` | (superseded by v5) | As v3, but `allergens` is always []: the core decides the Recipe's allergens from its ingredients (`crate::allergens`, ticket #93), keeping the Agent's `contains` only for an ingredient its table doesn't fully know; ingredient names plain enough to show their allergens |
| `recipe.v5.txt` | `recipe.write`, a week's background Recipes (`crate::recipes`) | As v4, without the photo search phrase (ticket #104: pictures are drawn by the core, no photo search) |
| `menu_cards.v1.txt` | (superseded by v2) | Knew the Plan's preferences and avoid-list only |
| `menu_cards.v2.txt` | (superseded by v3) | About 3x recipes-per-week Menu cards that fit the Plan, its avoid-list and diet, never a disliked cuisine, protein or dish type, liked ones favoured, varied proteins, a concrete photo phrase each; a card naming a disliked protein or one the diet excludes gets one retry with the problem |
| `menu_cards.v3.txt` | (superseded by v4) | As v2, without the photo phrase (ticket #104): title, subtitle and main protein name the real main ingredients and sides, since the core draws each card's picture from them |
| `menu_cards.v4.txt` | `menu.writeMenu` | As v3, plus the Plan's goals (each with what it asks: Save money means cheaper ingredients) and nutrition goals with their per-serving targets (ticket #106) |
| `swap_card.v1.txt` | (superseded by v2) | Knew the Plan's preferences and avoid-list only |
| `swap_card.v2.txt` | (superseded by v3) | One replacement card, different from the swapped card and the rest of the week, fitting the diet, likes and dislikes |
| `swap_card.v3.txt` | (superseded by v4) | As v2, without the photo phrase; title and subtitle name the real main ingredients (ticket #104) |
| `swap_card.v4.txt` | `menu.swapCard` | As v3, plus the Plan's goals and nutrition goals (ticket #106) |
| `video_import.v1.txt` | (superseded by v2) | One video's recipe from its caption, a page the caption links to, the creator's comments, then its subtitles and keyframes (frames passed as files), US units; `no_recipe` with the reason when the video cooks no dish, never an invented one; the frame showing the finished dish |
| `video_import.v2.txt` | `videoImport.start` (`crate::video`) | As v1, without the photo phrase and the dish frame (ticket #104: the card's picture is drawn by the core, not taken from the video) |
| `ratings.v1.txt` | `menu.writeMenu`, `menu.swapCard` (`crate::cookbook`) | Added after the Menu or swap prompt once the person rated a dish (ticket #108): the titles they rated 4-5 stars, to write more like them, and 1-2 stars, never to write again (the core also drops those from new Menus) |
| `menu_more.v1.txt` | `menu.writeMenu` (ticket #122) | Added after a Menu prompt for the missing cards when the core dropped a dish rated 1-2 stars and the Menu came up short: the cards already on it, so the Agent writes different ones |

Other tickets add theirs next to these (Menu cards, full Recipe, swap, Video import, Order, Store list).
