# Can I vibe code it? (episode template)

Every episode of "Can I vibe code it?" starts here. A wheel picks a famous app (Tinder, Notion, Duolingo...). We spend
**30 minutes researching** how it really works, then about 30 Claude Code agents build its core screen in parallel, one
ticket each: the hackathon setup from the earlier recipe-video project, ready in seconds.

Every episode ships three things:

1. **A functional demo**, for the video: it calls the real services in their **test / sandbox mode** (a test API key,
   Stripe test mode, a dev store...), so it works for real without spending money or touching real customers.
2. **Real foundations:** every outside service (carriers, stores, payments, logins, AI, email...) sits behind a typed
   adapter interface in `src/adapters/<service>/`, real by default, with a test-only fake so tests run offline.
3. **A guide** (`docs/BUILD-ON-TOP.md`) for viewers: how to run it themselves (accounts, keys, test vs live mode),
   what's built, and what to build next.

Episode repos are built private and fast, with no PR review loop (PRs merge straight away), then open-sourced (MIT)
after the video. The app is a web app (Vite + React + TypeScript with pnpm), with a minimal server only where a service's key must stay
server-side.

## Episode runbook

### Phase 1: Research (30 minutes)

1. **Spin the wheel.** Note the start time on the board; research ends at +30 min.
2. **Create the repo:** `scripts/new-episode.sh <app-slug>` (for example `scripts/new-episode.sh tinder`, or
   `--name "Google Maps"` for a display name). It creates the private repo `edouard38000/civci-<app-slug>` from this
   template in `~/code/`, adds the five triage labels, fills the placeholders and runs `pnpm install`. Try
   `--dry-run` first to see every command.
3. **Orchestrator session** in the new repo: put its session id and the clock in `docs/STATUS.md`.
4. **Research** the real app, writing notes in `docs/research/`:
   - how it works and its core flow (the one screen or feature we build);
   - for each outside service (**one adapter each**): the real API, its test / sandbox mode, the free tier and
     costs, its limits, and the account Edouard needs;
   - the accounts and keys to create go on the board (`docs/STATUS.md`, "Accounts and keys"), so Edouard can create
     them while the build starts.
5. `/grill-with-docs` on the core flow, then `/to-spec`.

### Phase 2: Build (no fixed time limit)

6. `/to-tickets`: **5–10 tickets.**
   - **Ticket 1 = the contract** (`src/contract.ts`: screen list, data shapes, and every adapter
     interface the other tickets need). Before freezing it, check every ticket's asks against it.
   - **Adapter tickets:** one per service: `real.ts` in test mode behind the interface, a test-only `fake.ts`, its
     `.env.example` block, and the minimal server route if the key must stay server-side (see
     `src/adapters/README.md`).
   - **Screen and component tickets.**
   - **Last ticket, every episode: "Guide: fill docs/BUILD-ON-TOP.md and the README for open source".** `docs/BUILD-ON-TOP.md`
     (accounts, keys, test vs live mode, what's built, what to build next, one section per adapter) and this README
     rewritten for viewers: what the app is, how to run it, how to build on top.
7. **Keys:** Edouard puts the test keys in `.env` (copied from `.env.example`). Never commit them.
8. **One Claude Code agent per ticket**, each in its own worktree. Ticket 1 first; the rest start once it merges.
9. **Merge as they land:** `gh pr merge <n> --squash`. Put a target time on the board if you want one.
10. **Demo:** `pnpm dev` on `main`, on camera, in test mode.

### After the video: open-source it

1. `LICENSE` is already there (MIT, inherited from this template); check the year and name.
2. **Check for secrets:** no keys, tokens or `.env` files in the tree or the history (`.env.example` holds names
   only)
   (`git log -p | grep -iE "api[_-]?key|secret|token|password"`, and a scanner such as `gitleaks detect` if you have
   it). Rotate anything that ever leaked; deleting it isn't enough once the repo is public.
3. Read `docs/BUILD-ON-TOP.md` and the README once more as a viewer would.
4. Make it public:
   `gh repo edit edouard38000/civci-<app-slug> --visibility public --accept-visibility-change-consequences`
5. **From then on, new PRs follow Edouard's review-loop rule for public repos** (the automated PR review loop and the
   merge gate). PRs no longer merge straight away.

## What's in the box

| Path | What it is |
|---|---|
| `AGENTS.md` (`CLAUDE.md` = `@AGENTS.md`) | Rules for builder agents and the Agent skills config |
| `docs/STATUS.md` | Live status board, owned by the orchestrator: app, session id, research clock, build target, shared facts, tickets |
| `docs/research/` | Phase 1 notes: how the real app works; per service the API, sandbox, free tier, costs, account |
| `docs/BUILD-ON-TOP.md` | The viewer guide: accounts, keys, test vs live mode, what's built, what to build next |
| `docs/agents/` | Matt Pocock skills config: GitHub Issues via `gh`, the five triage labels, domain docs |
| `GLOSSARY.md`, `docs/DECISIONS.md` | Empty skeletons the grill fills in |
| `src/contract.ts` | The shared contract, empty until ticket 1 freezes it |
| `src/adapters/` | One folder per outside service: interface, `real.ts` (test mode by default), test-only `fake.ts`; `example/` shows the pattern |
| `.env.example` | Every env variable, no values; copy to `.env` (git-ignored) and fill in the test keys |
| `src/screens/`, `src/components/`, `src/data/` | One folder per ticket; `src/data/` holds static content and test fixtures |
| `LICENSE` | MIT, so episodes are ready to open-source |
| `.claude/settings.json` | Allows `gh pr`, `gh issue` and `pnpm` so agents don't stall on permission prompts |
| `scripts/new-episode.sh` | Creates an episode repo from this template |

## Commands

```sh
pnpm install
cp .env.example .env   # then fill in the test keys
pnpm dev        # full-screen app shell at http://localhost:5173
pnpm typecheck
pnpm build
pnpm test       # Vitest, offline (test-only fakes)
```

pnpm comes through corepack (`corepack pnpm ...`, or `corepack enable` once) if it isn't on your PATH.
