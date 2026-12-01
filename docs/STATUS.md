# HelloFork status board

**Owned by the orchestrator** (the meal-kit episode session). Builders read this file on `main`
(`git fetch origin main && git show origin/main:docs/STATUS.md`) before starting a step and before opening a PR,
and message the orchestrator instead of editing it.

## Episode

| What | Value |
|---|---|
| App being cloned | the meal-kit service (US flow), ordering through Instacart |
| Our app | HelloFork v1: a Tauri 2 desktop app on the person's own AI agent |
| Research | `docs/research/` |
| Spec | #1 |
| CI | the home server runner `self-hosted` |

## Where it stands (2026-12-01)

- **Built.** The whole v1 flow is on `main`: onboarding (Agent, Instacart reach, Store), Plan picker, Menu with quick
  view, Recipe page and cook mode, Box, Order (cart fill or Store list), Past weeks, Video import, Phone companion and
  the release workflow. All 15 build tickets (#2–#16) and their follow-up fixes are merged.
- **Parity run (2026-11-30 to 12-01).** The audit in the parity list (#64) found 18 partial and 8 missing rows and
  bugs B1–B8. All of them are now closed except two partial rows: ingredient thumbnails and step photos, which no
  licensed source gives. Totals went from matched 24, partial 18, missing 8 to matched 48, partial 2, missing 0
  (out of scope 30, n/a 2 both times). The "Outside checks" section of the parity list has the aggregate results.
- **Demo pass (#15):** the whole flow runs on the Mac up to the Order button. The live Instacart cart run waits for
  Edouard, on camera.

### Merged in the parity run

| PR | Issue | What it did |
|---|---|---|
| #65 | #56 | Small fixes: nav hidden until onboarding is done, Pantry staples editable in Settings, Cook again says when the card is already there, Video import wording. |
| #66 | #52 | Box and Order wait for every picked Recipe, whichever way the Order screen is reached (B4, B5). |
| #68 | #55 | Menu keeps its failure reason (B1), offers to write the rest of a short week, card labels with an info button, a featured card, "Pick for me". |
| #69 | #53 | One unit ladder for the recipe page, cook mode and the Box (B2); neutral cooking oils merge into one Box line. |
| #70 | #54 | Clean restarts: Agent runs recorded and killed, cut-off recipe writes start again (B7); the phone link prefers the Wi-Fi address (B6). |
| #71 | #57 | Plan gains a diet and likes / dislikes for cuisines, proteins and dish types; the Menu prompts use them. |
| #73 | #72 | Half ounces kept; the Fill List covers the Box; one set of scaling cases for Rust and TS; one Order result entry per Box line. |
| #74 | #59 | Step titles, per-ingredient allergens ("contains"), cook-mode timers that survive a step change (B3). |
| #76 | #62 | Store step honours the ZIP, lists grocers only, says when no Store is found, checks a typed name (B8). |
| #77 | #58 | Plan picker in steps: one question per step, progress bar, Back / Next, step in the URL, draft kept until Save. |
| #78 | #75 | Order screen shows one row per Fill List line. |
| #79 | #67 | Pantry staples defaults come from the core (`Settings.defaultStaples`). |
| #80 | #61 | Quick view on the Menu: modal on wide screens, full-screen sheet on phones, closes with ×, backdrop or Escape. |
| #81 | #60 | Scaling fixtures from HelloFork's own recipes at 2, 3, 4 and 6 people, run by both Rust and TS. |
| #83 | #82 | README gaps found by a README-only newcomer check. |
| #84 | #63 | Edge-state tests: `tests/it/edge_states.rs` and `src/edgeStates.test.tsx`. |
| #85 | none | The restart write test waits up to 120 s on a loaded runner. |
| #88 | #86 | Whole flow on a clean data folder: `tests/whole_flow.rs` and `src/wholeFlow.test.tsx`. |
| #90 | #89 | This file and the parity list after the parity run. |
| #91 | #87 | Core integration tests as one binary in `tests/it/`, shared fake Agent CLI in `tests/common/`, lighter debug info: the Core CI job went from 11–18 min to under 1 min. |

### Still open

- **#44, going public:** Edouard's checklist (repo name, `scripts/release-setup.sh`, make public, Actions approval for
  outside contributors, tag v0.1.0, then the edtheginger-site download page).

### Known follow-ups (not ticketed)

- A clock seam in `CoreConfig`, so tests can roll weeks into Past weeks without waiting for a real week.
- A pinch with no amount reads "a pinch", so no line is ever blank. Kept on purpose for now; a stated pinch amount may read better.
- Demo mode (#94): "Try it without an Agent" on Choose your AI. The core's Demo Agent answers Menus, swaps and
  Recipes from `crates/hellofork-core/demo/recipes.json` (24 original 2-serving recipes) through the same checks as
  an Agent's answers; no Instacart (Store list only), no Video import; a Demo badge in the header.

## Shared facts (latest wins)

| What | Current truth |
|---|---|
| Core | Rust `crates/hellofork-core`, one entry point `Core::call`; method list in `METHOD_NAMES`, desktop-only ones in `DESKTOP_ONLY` |
| Storage | SQLite through sqlx; data folder overridable with `HELLOFORK_DATA_DIR` (absolute path) |
| Menu cards | `menu_cards.source` is `agent` or `person`; writing a new Menu replaces Agent cards only |
| Phone | axum companion server, pairing token, desktop-only methods answer 403 |
| Release | `.github/workflows/release.yml`: signed and notarized macOS universal, Windows NSIS, Tauri updater; download names `HelloFork_universal.dmg`, `HelloFork_x64-setup.exe` |
| Guide | `README.md`, `docs/BUILD-ON-TOP.md` |

## Tickets

| Ticket | Issue | PR | State |
|---|---|---|---|
| 1. Contract freeze | #2 | #17 | merged |
| 2. Local storage | #3 | #19 | merged |
| 3. Desktop shell | #4 | #31 | merged |
| 4. Agent runner and onboarding | #5 | #21 | merged |
| 5. Photos | #6 | #18 | merged |
| 6. Box | #7 | #20 | merged |
| 7. Plan picker and Menu | #8 | #26 | merged |
| 8. Recipe page and cook mode | #9 | #27 | merged |
| 9. Order | #10 | #22 | merged |
| 10. Past weeks | #11 | #33 | merged |
| 11. Video import | #12 | #32 | merged |
| 12. Phone companion | #13 | #37 | merged |
| 13. Release | #14 | #43 | merged |
| 14. End-to-end demo pass | #15 | #45 | merged |
| 15. README and build-on-top guide | #16 | #48 | merged |

Follow-up fixes merged: #28, #29, #30, #35, #38, #41, #42, #47, #50.

Parity run: audit #64, then the PRs listed under "Merged in the parity run" above.
