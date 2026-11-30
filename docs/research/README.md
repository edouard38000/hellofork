Phase 1 research notes (30 minutes), written by the orchestrator before the grill. Suggested files:

- `app.md`: how the real app works, its core flow, the one screen or feature we build.
- `services.md`: one section per outside service a real version needs (one adapter each):
  - the real API (docs link, the calls we need);
  - its test / sandbox mode (test keys, sandbox URL, dev store...) and how close it is to live;
  - the free tier and costs, rate limits;
  - the account Edouard needs and how to get the keys; whether a key must stay server-side.

The accounts and keys to create also go on `docs/STATUS.md` ("Accounts and keys"). This feeds the adapter interfaces
in `src/contract.ts`, `.env.example` and `docs/BUILD-ON-TOP.md`.
