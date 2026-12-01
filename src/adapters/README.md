# Adapters

HelloFork's front end never talks to an outside service. Every service (the Agent, Instacart through the Agent,
yt-dlp, the Phone companion...) lives in the **Rust core** (`crates/hellofork-core`), and the front
end reaches the core through one adapter per service. The interfaces and every type they take and return are in
`src/contract.ts`.

```
src/adapters/
  transport/       how the real adapters reach the core
    tauri.ts       desktop: invoke("core_call", { method, args })
    http.ts        phone: POST /api/<method> to the Phone companion, Authorization: Bearer <pairing token>
    index.ts       picks one on first call (Tauri when __TAURI_INTERNALS__ is there, else HTTP)
  <service>/
    index.ts       the interface's types and the instance screens import (the real one)
    real.ts        one core API call per method ("<service>.<method>", named arguments)
    fake.ts        TEST-ONLY: answers offline from the shared fixtures; never imported by the app
  fixtures.ts      TEST-ONLY: src/data/fixtures/*.json as one store the fakes share
  fake.ts          TEST-ONLY: createFakeAdapters(), every fake over one store
  index.ts         adapters (all real ones), <AdaptersProvider>, useAdapters()
```

Services: `agent`, `menu` (Plan and Menu), `recipe`, `order` (Box and Order), `video-import`, `cookbook`, `phone`,
`settings`, and `jobs` (shared by every long-running service).

One adapter isn't a core service: `share` (ticket #109) puts the Recipe text on the clipboard and opens the share
sheet. On the desktop it calls the shell's `clipboard-manager` and `sharekit` plugins, on the Phone companion the
browser's own clipboard and share sheet; the text itself comes from the core (`recipe.shareText`). It sends nothing
anywhere: the person picks where the text goes.

## Rules

- **Screens use `useAdapters()`** (or import a service's `index.ts`). Never `real.ts`, `fake.ts`, `transport/`, `fetch`
  or `invoke` in a screen.
- **Logic goes in the core.** A real adapter method is one line: `t.call("<service>.<method>", { ...args })`. The core
  method of the same name (`crates/hellofork-core/src/api/<service>.rs`) does the work. Until its ticket fills it, it
  answers `CoreError { code: "not_built_yet" }`.
- **Same names on both sides.** `CORE_METHODS` in `src/contract.ts`, the Rust method table and
  `src/data/fixtures/methods.json` list the same methods; a test on each side checks it.
- **Fakes are for tests only.** Wrap a screen in `<AdaptersProvider value={createFakeAdapters()}>`. The app and the
  demo never use a fake.
- **Shared fixtures.** `src/data/fixtures/*.json` is parsed by the Rust tests and validated by the TS tests against the
  JSON Schema the core generates (`src/data/schemas/contract.schema.json`; after changing a Rust type, run
  `UPDATE_SCHEMAS=1 cargo test -p hellofork-core`).
- **Keys** belong to the person and are set in Settings (the core stores them). Nothing goes in `.env` today; a ticket
  that adds a variable lists it in `.env.example`.
- **Try it without a front end:** `cargo run -p hellofork-core --bin hellofork-dev -- call menu.getMenu '{"week":"2026-W49"}'`.
