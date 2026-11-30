# Build on top of this the meal-kit service clone

This repo comes from an episode of "Can I vibe code it?": we researched how **the meal-kit service** works for 30 minutes, then
Claude Code agents built its core screen in parallel. It talks to **real services**, in their test / sandbox mode by
default. This guide shows how to run it yourself, what's built, and what to build next.

<!-- The "Guide" ticket fills every <placeholder> and adds one section per adapter in src/adapters/. -->

## What this is and isn't

- **It is** a working foundation: the core flow of the meal-kit service (<the core screen>), wired to real services through typed
  adapters (`src/adapters/`), runnable for free in test mode.
- **It isn't** a full replacement for the meal-kit service: <what's missing, e.g. no accounts, no database, no notifications, one
  country, no edge cases>. It was built fast for a video; read the code before trusting it with real money or real
  customers.

## Run it yourself

1. Install: `corepack pnpm install` (Node <version>+).
2. Create the accounts below (each has a free test / sandbox mode) and copy the env file:
   `cp .env.example .env`, then fill in the test keys. `.env` is git-ignored; never commit it.
3. Start it: `corepack pnpm dev`, then open http://localhost:5173.
4. Demo flow: <the clicks shown in the video>.
5. Tests run offline, no keys needed: `corepack pnpm test`.

### Accounts and keys

| Service | Used for | Sign up | Test mode | Free tier / cost |
|---|---|---|---|---|
| <Service> | <what the app uses it for> | <https://link-to-signup> | <test keys / sandbox URL> | <free in test mode; live price> |

### Test vs live mode

Every adapter runs in **test mode** unless you switch it: `VITE_<SERVICE>_MODE=test` (default) or `live`. Test mode
uses the service's sandbox: no money moves, no real customers or shipments. Before going live, read each service's
section below: live keys, real charges, and what's not built yet.

Secret keys have no `VITE_` prefix and are only read by the minimal server (<where it lives, e.g.
`server/` or the Vite middleware in `vite.config.ts`>); `VITE_` variables end up in the browser.

## Services (one section per adapter)

### <Service> (`src/adapters/<service>/`)

- **What it does in the app:** <e.g. buys a shipping label for the parcel on the checkout screen>.
- **Real service:** <Service name>, docs: <https://link-to-api-docs>.
- **Env vars:** `VITE_<SERVICE>_MODE`, `VITE_<SERVICE>_TEST_URL`, `VITE_<SERVICE>_LIVE_URL`, `<SERVICE>_SECRET_KEY`
  (server-side only).
- **Steps:**
  1. Create an account at <link> and open the developer / API settings.
  2. Copy the test key into `.env` as `<SERVICE>_SECRET_KEY`.
  3. Run the demo flow; check the call in the service's test dashboard (<link>).
  4. Going live: <switch to live keys, verify the account, set `VITE_<SERVICE>_MODE=live`>.
- **Costs and limits:** <free tier, price per call, rate limits>.
- **What's not built:** <webhooks, refunds, retries, errors other than the happy path...>.

## What's built

| Part | Where | State |
|---|---|---|
| <Screen> | `src/screens/<Name>/` | <works end to end in test mode> |
| <Adapter> | `src/adapters/<service>/` | <calls covered> |

## What to build next

Ideas, in rough order, for turning this foundation into a real product:

1. <e.g. user accounts and a database for what the app now keeps in memory>
2. <e.g. webhooks from <Service> so the app hears about events it didn't start>
3. <e.g. error and loading states, beyond the happy path>
4. <e.g. deploy: host the web app and the minimal server, set live keys as secrets>

To add a service, follow `src/adapters/README.md`: an interface in `src/contract.ts`, `real.ts` in test mode,
a test-only `fake.ts`, a block in `.env.example`, and a section here.

## License

MIT, see `LICENSE`.
