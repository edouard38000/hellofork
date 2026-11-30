# Decision log

One entry per decision. Each has the decision, why, and the trade-off we accepted. Status is Accepted or Proposed.
Appended by the orchestrator during `grill-with-docs` and `to-spec`.

## ADR-001 Web app, Vite + React + TypeScript, minimal server only for secret keys
Status: Accepted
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

<!--
## ADR-NNN <title>
Status: Accepted | Proposed
Decision:
Why:
Trade-off:
-->
