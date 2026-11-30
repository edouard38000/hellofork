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

## Where it stands (2026-11-30)

- **Build done.** All 15 tickets (#2–#16) and their follow-up fixes are merged on `main`.
- **Demo pass (#15):** the whole flow runs on the Mac up to the Order button. The live Instacart cart run waits for
  Edouard, on camera.
- **Before going public:** #44, Edouard's checklist (repo name, `scripts/release-setup.sh`, make public, Actions
  approval for outside contributors, tag v0.1.0, then the edtheginger-site download page).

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
