# Can I vibe code it? — a meal-kit app

One episode of "Can I vibe code it?": 30 minutes of research on **the meal-kit service**, then about 30 Claude Code agents build its
core screen in parallel, one ticket each. Every episode ships a functional demo that calls the real services in their
test / sandbox mode, real foundations (every outside service behind a typed adapter), and a guide for viewers to run it
themselves and build on top (`docs/BUILD-ON-TOP.md`). The orchestrator session owns the research, the spec, the tickets, `docs/STATUS.md`
and the merges.

Read before any work: `docs/STATUS.md` on `origin/main`, `GLOSSARY.md` (the app's words), `docs/DECISIONS.md`, the spec
issue your ticket links to, `docs/research/`, and `src/contract.ts`.

## Rules for builder agents

- **Stack: Tauri 2 desktop app (ADR-003 in `docs/DECISIONS.md`; ADR-001 is superseded).** A Rust core library crate
  (no Tauri dependency, builds and tests anywhere) holds all logic; a thin Tauri shell exposes it as commands; the
  Vite + React + TypeScript (pnpm) front end is screens only and reaches Rust through the adapters' transport (Tauri
  `invoke` on the desktop, HTTP to the Phone companion server on the phone). Pin Tauri crates and plugins to 2.x.
  Reuse first (ADR-006): lift from the earlier recipe-video project and the earlier shopping tool as your ticket says, and name what you lifted in the PR.
- **One ticket = one PR = one owner per folder.** Stay inside the paths your ticket lists; another agent owns the rest.
  Typical split: one folder under `src/screens/`, `src/components/` or `src/adapters/` per ticket.
- **Ticket 1 freezes the shared contract.** `src/contract.ts` holds the screen list, the data shapes and **every adapter interface the other tickets need** (with the data types those interfaces take and return).
  Before freezing it, ticket 1 checks every other ticket's asks, line by line, against the contract: each thing a
  ticket must show or do has to be reachable from the contract's props and adapter methods. (In the practice run two
  tickets couldn't meet a line because the frozen props lacked the data.) Ticket 1 writes it; every other ticket
  builds on it once ticket 1 has merged. Don't change `src/contract.ts` unless your ticket says so; if it must change,
  message the orchestrator.
- **Adapters, real services in test mode.** Every outside service (carriers, stores, payments, logins, AI, email,
  maps...) is an interface in `src/adapters/<service>/`, its types in `src/contract.ts`. The default implementation is
  the **real** one (`real.ts`), using the service's **test / sandbox mode** where it has one (a label API's test key,
  Stripe test mode, a dev store...), so the demo is functional without spending money or touching real customers.
  Live mode only when `VITE_<SERVICE>_MODE=live`. Screens and components never call a service directly; they go
  through the adapter. See `src/adapters/README.md`.
- **Fakes are for automated tests only.** Tests run offline: a test-only `fake.ts` per adapter, or `fetch` stubbed.
  The app and the demo never use a fake.
- **Happy path first.** The app has to look right and work on camera in the demo flow, against the real test-mode
  services. No edge cases, no loading or
  error states the demo never hits.
- **The look.** Full-screen, readable on a laptop held up to a camera: big type, high contrast, no tiny controls.
  Match the real app's layout and colours closely enough to be recognised.
- **Before opening the PR:** `pnpm typecheck`, `pnpm build` and `pnpm test` (offline). If your ticket adds a real
  adapter, also try it once in test mode with the keys from `.env`, and say in the PR whether you could. Report
  anything you couldn't meet in the PR body.
- **Read the board.** Read `docs/STATUS.md` from `origin/main` before each step and before opening the PR
  (`git fetch origin main && git show origin/main:docs/STATUS.md`). If the board says the build is
  wrapping up, only finish what you have; start nothing new.
- **Never edit `docs/STATUS.md` yourself.** If you change something another ticket depends on, or you're blocked,
  message the orchestrator session (its id is on the board) with SendMessage.
- **Every PR gets a Claude review.** `.github/workflows/review.yml` reviews trusted authors' PRs on every push and ends
  with `Verdict: ship` or `Verdict: hold`; its header says how outside PRs are handled. The orchestrator merges with
  `gh pr merge --squash` once the checks are green and no must-fix or should-fix is left. Keep PRs small so they merge
  cleanly; rebase on `origin/main` if they conflict.
- **Never commit secrets.** Keys live in `.env` (git-ignored); every variable is listed, without values, in the
  committed `.env.example`. If you add a variable, add it there. Secret keys never get the `VITE_` prefix (that ships
  them to the browser). The repo is public.

## Agent skills

### Issue tracker

Issues and tickets live in GitHub Issues on edouard38000/hellofork, via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See
`docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` at the repo root, and every ADR in `docs/DECISIONS.md`. See `docs/agents/domain.md`.
