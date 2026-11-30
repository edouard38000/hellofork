# the meal-kit service live status board

**Owned by the orchestrator.** Every session reads this file on `main`
(`git fetch origin main && git show origin/main:docs/STATUS.md`) **before starting a step and before opening a PR**.
The orchestrator session (`the meal-kit episode orchestrator`, the meal-kit episode session that dispatched you (builders report back to it directly)) keeps it current. When you change
anything another session depends on (the contract, a shared component, a decision), **message the orchestrator with
SendMessage** (`to: <orchestrator-session-id>`). Don't edit this file yourself: the orchestrator relays the change to
the sessions it affects.

## Episode

| What | Value |
|---|---|
| App being cloned | the meal-kit service |
| Core screen | HelloFork v1: the whole a US meal-kit service flow as a desktop app |
| Research | `docs/research/` |
| Spec | #1 |
| Orchestrator session | the meal-kit episode session that dispatched you (builders report back to it directly) |

## Clock

| Phase | Mark | Time | Rule |
|---|---|---|---|
| Research (30 min) | Start | `2026-11-30` | wheel spun, repo created |
| Research (30 min) | End | `<HH:MM>` (+30 min) | `docs/research/` notes, grill and spec done |
| Build | Start | `<HH:MM>` | tickets out, agents dispatched |
| Build | Target | `<HH:MM or none>` | optional; no fixed limit |
| Build | Demo | `<HH:MM>` | `pnpm dev` on `main`, on camera |

## Shared facts (latest wins)

- 2026-11-30: tickets #2–#16 filed. #2 (contract freeze) is building on the Mac; #3–#7 start when it merges. the home server was full at dispatch.
- CI runs on the home server runner `self-hosted`.

| What | Current truth | Since |
|---|---|---|
| Contract | `src/contract.ts`: not frozen yet (ticket 1) | <HH:MM> |
| Adapters | <one per outside service, e.g. `payments`, `auth`; real, in test mode> | <HH:MM> |
| Look | <colours, font, reference screenshot> | <HH:MM> |
| Demo flow | <the clicks we show on camera> | <HH:MM> |

## Accounts and keys

From the research (`docs/research/`). Edouard creates each account and puts the test keys in `.env` (never committed;
names in `.env.example`).

| Service | Adapter | Account to create | Test / sandbox mode | Env vars | Free tier / cost | State |
|---|---|---|---|---|---|---|
| <Stripe> | `payments` | <link> | <test mode keys> | `VITE_PAYMENTS_MODE`, `PAYMENTS_SECRET_KEY` | <free in test mode> | to create |

## Tickets

| Ticket | Issue | Owns | Blocked by | State |
|---|---|---|---|---|
| T1 contract | #<n> | `src/contract.ts`, `src/data/` | none | waiting |
| T<n> adapter <service> | #<n> | `src/adapters/<service>/` | T1 | waiting |
| T<n> screen <name> | #<n> | `src/screens/<Name>/` | T1 | waiting |
| T<last> Guide | #<n> | `docs/BUILD-ON-TOP.md`, `README.md` | all other tickets | waiting |
