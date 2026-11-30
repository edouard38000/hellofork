# Adapters

Every outside service the app talks to (carriers, stores, payments, logins, AI, email, maps...) is an **adapter**: a
typed interface with a real implementation behind it. The demo calls the real service, in its **test / sandbox mode**
(a test API key, Stripe test mode, a dev store...), so it works on camera without spending money or touching real
customers.

```
src/adapters/<service>/
  index.ts   the interface (types from src/contract.ts) and the instance screens import (the real one)
  real.ts    the real service; test mode by default, live when VITE_<SERVICE>_MODE=live
  fake.ts    TEST-ONLY: lets automated tests run offline; never imported by the app
```

## Rules

- **Types in the contract.** Ticket 1 declares `<Service>Adapter` and the types it takes and returns in
  `src/contract.ts`. `index.ts` re-exports them.
- **Screens only import `index.ts`.** Never `real.ts` or `fake.ts`, never `fetch` in a screen.
- **Real by default, test mode by default.** `env.ts` picks the base URL from `VITE_<SERVICE>_MODE` (`test` unless set
  to `live`) and `VITE_<SERVICE>_TEST_URL` / `_LIVE_URL`. Read settings when a call is made, not at import, so tests
  and builds never need keys.
- **Fakes are for tests only.** Tests run offline: pass `fake.ts` to the code under test, or stub `fetch`. The demo
  never uses a fake.
- **Keys:** in `.env` (git-ignored), every variable listed in `.env.example`. `VITE_` vars ship to the browser, so a
  secret key (payments, AI, email, label APIs...) has no `VITE_` prefix and is used only by a **minimal server**: a
  small Vite middleware or tiny server that proxies just the calls needing it. Keep it as small as the service allows.
- **Document it.** Every adapter gets a section in `docs/BUILD-ON-TOP.md` and a block in `.env.example`.

`example/` is a working template of the pattern; `adapters.test.ts` shows how to test the mode switch, the real
adapter with `fetch` stubbed, and a fake. Delete `example/` (and its `.env.example` block) once the episode has its own
adapters.
