# Build on top of HelloFork

HelloFork is a free desktop app (macOS and Windows) that gives you a meal kit's weekly experience on the AI you
already use: a Plan, a weekly Menu your Agent writes, recipe pages and cook mode, a Box of every ingredient, and an
Order that your Agent puts in your own Instacart cart. This guide shows how to run it from source, how the pieces
fit, and what to build next. The words used here (Plan, Menu, Box, Pantry item, Store, Order, Agent, Phone
companion, Video import) are defined in [`GLOSSARY.md`](../GLOSSARY.md); the decisions behind the design are in
[`docs/DECISIONS.md`](DECISIONS.md).

## What this is and isn't

- **It is** a working app: every screen of the flow (onboarding, Plan, Menu, recipe page, cook mode, Box, Order,
  Past weeks, Video import, Phone companion) runs against your real Agent and, with Claude Code, your real Instacart
  cart. All logic lives in one Rust library, so a new front end (the MCP App version, say) reuses it as is.
- **It isn't** a finished product. There are no accounts, no sync between computers, no prices or budgets, one
  household, US units only, and Instacart is the only grocery service. HelloFork never pays or checks out: the person
  always does that on Instacart. It was built fast for a video, so read the code before you build a business on it.

## Run it from source

You need Node 22+ with pnpm 12 (`corepack enable`; on Node 25+, `npm i -g corepack` first), Rust 1.94+ and
[Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/) for your system (Xcode's command line tools on a
Mac; WebView2 and the MSVC build tools on Windows).

```sh
git clone https://github.com/edouard38000/hellofork.git
cd hellofork
corepack enable
pnpm install
sh scripts/fetch-yt-dlp.sh      # the pinned yt-dlp for Video import, checked against its SHA-256 (git-ignored)
pnpm tauri dev                  # the desktop app, with hot reload for the screens
```

- On Windows, run `scripts/fetch-yt-dlp.sh` from Git Bash (or any `sh`). `pnpm tauri dev` fails without the yt-dlp
  binary in `src-tauri/binaries/`, because Tauri's `externalBin` requires it.
- ffmpeg isn't bundled: the core downloads a static build into `<data folder>/bin/` with the `ffmpeg-sidecar` crate
  the first time the app starts, and falls back to an installed ffmpeg if that download fails.
- `pnpm dev` alone opens the screens in a browser, but with no core behind them every call fails: the browser build
  expects the Phone companion. Use `pnpm tauri dev` for the app.
- To build the installable app on your machine: `pnpm tauri build` (a `.app` and `.dmg` on a Mac, an NSIS
  `-setup.exe` on Windows).

### A clean data folder: `HELLOFORK_DATA_DIR`

The app keeps everything in its data folder: `~/Library/Application Support/com.hellofork.desktop/` on a Mac,
`%APPDATA%\com.hellofork.desktop\` on Windows. Inside are the SQLite database (`hellofork.db`), the dish photos
(`photos/`), ffmpeg (`bin/`) and the private files (`secrets/`: the Pexels key and the Phone companion's pairing
token).

To try a change without touching your real data, start the app on another folder (an absolute path; empty, unset or
relative means the usual folder):

```sh
HELLOFORK_DATA_DIR="$HOME/hellofork-demo" pnpm tauri dev
```

Delete that folder to start onboarding from scratch again.

### Tests and checks

Everything runs offline, with no Agent, no Instacart and no keys:

```sh
pnpm typecheck
pnpm build
pnpm test                                                    # screens, against test-only fake adapters
cargo fmt --all --check
cargo clippy -p hellofork-core --all-targets -- -D warnings
cargo test -p hellofork-core                                 # the core, with a fake Agent CLI on PATH
```

CI (`.github/workflows/ci.yml`) runs the same commands on every pull request. The core builds and tests on Linux too
(it has no Tauri dependency); the desktop shell (`src-tauri`) needs the desktop toolchain, so plain `cargo` commands
at the root stay on the core.

## Set up your Agent and Instacart

HelloFork runs the person's own Agent CLI, unmodified, as a one-shot subprocess. It never shows a login screen and
never reads, stores or passes on Agent credentials (ADR-003). Onboarding finds the CLI, checks that it's signed in,
and can open each tool's official install and sign-in steps in a terminal window:

| Agent | Install | Sign in | Instacart |
|---|---|---|---|
| [Claude Code](https://code.claude.com/docs/en/setup) | `curl -fsSL https://claude.ai/install.sh \| bash` (Mac), `irm https://claude.ai/install.ps1 \| iex` (Windows PowerShell) | `claude` (type `/login` if it doesn't ask) | Full cart fill with the claude.ai Instacart connector |
| [Codex CLI](https://developers.openai.com/codex/cli) | `npm install -g @openai/codex` | `codex login` | Store list, unless a reach check finds an Instacart tool |
| [Gemini CLI](https://github.com/google-gemini/gemini-cli) | `npm install -g @google/gemini-cli` | `gemini`, then "Login with Google" | Store list, unless a reach check finds an Instacart tool |

Claude Code needs a paid Claude plan. For the **full cart fill**, add the Instacart connector to your claude.ai
account ([claude.ai/settings/connectors](https://claude.ai/settings/connectors); onboarding's "Connect
Instacart" step opens it), then press Check in HelloFork. The reach check runs Claude Code once and reads its init event, which lists the connector's tools
(`mcp__claude_ai_Instacart__cart`, `..._retailers`, `..._search_products`). For Codex and Gemini, the check asks the
Agent to list a few Instacart retailers with its own Instacart tool. The result is saved as "full cart fill" or "list
only" (ADR-004):

- **Full cart fill:** pressing Order runs one Agent job that looks at the Store's cart first (read only), asks the
  person before emptying a cart that already has items, adds one product per Box line, and reports what was added,
  what wasn't found and the checkout link. It never checks out or pays.
- **List only:** Order shows a Store list with one Instacart search link per item. No Agent run and no key.

Try the Agent runner without the app:

```sh
cargo run -p hellofork-core --bin hellofork-dev -- run claude "Write one dinner recipe." --schema RecipeDraft
cargo run -p hellofork-core --bin hellofork-dev -- call agent.detectAll
```

`hellofork-dev` keeps its data in `./.hellofork-dev` (change it with `--data-dir`).

## Dish photos: Pexels or Openverse

Every Menu card carries a photo search phrase that the Photos service resolves. With a Pexels key it searches
[Pexels](https://www.pexels.com/api/) first; without one, [Openverse](https://openverse.org/) (no key needed). The
photo's credit and license are stored with it and shown on the recipe page. The app works fully without a Pexels key.

- **In the app:** get a free key at [pexels.com/api](https://www.pexels.com/api/) and paste it in Settings → Dish
  photos. The core saves it in `<data folder>/secrets/pexels-key`, a file only your user can read. It is never
  sent anywhere but Pexels.
- **For the live photo check,** export `PEXELS_KEY` in your shell for that one command:
  `PEXELS_KEY=<your key> cargo run -p hellofork-core --example photo_contact_sheet`. Nothing loads `.env`
  automatically, and the app itself never reads the variable.
- Never paste the key into a chat, an issue or a commit. If one leaks, delete it on Pexels and make a new one.

## How the pieces fit

```
React screens (src/screens/)                 one folder per screen, screens only
   │  useAdapters()
Adapters (src/adapters/<service>/)           agent, menu, recipe, order, photos, video-import, phone, settings, jobs
   │  real.ts: t.call("<service>.<method>", { ...args })
Transport (src/adapters/transport/)          Tauri invoke on the desktop, HTTP to the Phone companion on the phone
   │
Core::call(method, args)                     crates/hellofork-core/src/api/methods.rs
   │
hellofork-core                               Agent runner, Menu, Recipes, Box, Order, Photos, Video import,
                                             Phone companion server, SQLite store (sqlx)
```

- **The contract.** [`src/contract.ts`](../src/contract.ts) holds the screen list, every data type (named after the
  glossary) and one adapter interface per service. The Rust core mirrors the same types with serde
  (`crates/hellofork-core/src/types/`), so the JSON crosses unchanged. The shared fixtures in
  `src/data/fixtures/*.json` are parsed by the Rust tests and validated by the TypeScript tests against the JSON
  Schema the core generates (`src/data/schemas/contract.schema.json`); after changing a Rust type, run
  `UPDATE_SCHEMAS=1 cargo test -p hellofork-core`.
- **`Core::call` and `METHOD_NAMES`.** `crates/hellofork-core/src/api/methods.rs` is the method table: one line per
  core API method (`"menu.getMenu" => get_menu(week: WeekId);`). The `core_methods!` macro turns it into
  `Core::call(method, args)`, which parses the named JSON arguments and calls the typed method, and into
  `METHOD_NAMES`, the list of every method. `CORE_METHODS` in `src/contract.ts` and `src/data/fixtures/methods.json`
  list the same names; a test on each side fails if they drift. `DESKTOP_ONLY` lists the methods the Phone companion
  refuses (onboarding, Settings, Order, Video import, the companion itself).
- **One caller for everything.** The Tauri shell (`src-tauri/src/lib.rs`, one `core_call` command), the Phone
  companion server and `hellofork-dev` all go through `Core::call`, so a new method never touches them.
- **Adapters.** Each service in `src/adapters/<service>/` has `index.ts` (its types and the instance screens import),
  `real.ts` (one core call per method) and a test-only `fake.ts` that answers from the shared fixtures. Screens only
  call `useAdapters()`; they never import `real.ts`, `fake.ts`, the transport, `fetch` or `invoke`. See
  [`src/adapters/README.md`](../src/adapters/README.md).
- **Long jobs.** Writing a Menu, Video import and Order run as jobs: the method returns a job id, the screen polls
  `jobs.get`, and a job can stop to ask the person a question (`order.answer` for "empty your cart?").
- **Prompts.** Every prompt sent to the Agent is a versioned text file in `crates/hellofork-core/prompts/`
  (`recipe.v1.txt`, `order_fill.v1.txt`...). Change one by adding the next version and pointing
  `crates/hellofork-core/src/agent/prompts.rs` at it; the
  [prompts README](../crates/hellofork-core/prompts/README.md) lists them all. Every Agent answer is validated against a JSON
  Schema (`schemars`), with one retry that sends the validation error back.
- **The Tauri shell** (`src-tauri/`) has no logic of its own: it opens the window, picks the data folder
  (`HELLOFORK_DATA_DIR` or the OS app-data folder), passes the bundled yt-dlp sidecar's path to the core, starts the
  ffmpeg download, and checks for updates in release builds.

### Add a core method, end to end

1. Add its line to the table in `crates/hellofork-core/src/api/methods.rs` and write the method in the service's
   module (`crates/hellofork-core/src/api/<service>.rs`), with the logic in the matching core module.
2. Add the name to `CORE_METHODS` in `src/contract.ts` and to `src/data/fixtures/methods.json`, and the method to
   the service's adapter interface in `src/contract.ts`.
3. Add one line to the service's `real.ts` and an offline answer to its `fake.ts`.
4. If the phone must not call it, add it to `DESKTOP_ONLY`.
5. Test the core method with `cargo test -p hellofork-core` and the screen with `pnpm test` against the fakes. Try it
   for real with `cargo run -p hellofork-core --bin hellofork-dev -- call <service>.<method> '{"...":"..."}'`.

## The Phone companion

"Open on your phone" starts an axum server inside the app (`crates/hellofork-core/src/companion.rs`), bound to the
computer's local network address on port 47321 when it's free (any free port otherwise). It serves the same built
screens plus the HTTP transport: `POST /api/<method>` runs `Core::call`. The QR code carries the local URL and a
random pairing token, kept in `<data folder>/secrets/` so a phone's saved link keeps working across restarts;
requests without the token are refused. The phone gets the Menu, recipe pages, cook mode and the Box checklist;
Order, onboarding and Settings stay on the computer. Because the page is plain HTTP, cook mode keeps the phone's
screen awake with the NoSleep.js fallback.

Try it without the desktop app: `pnpm build`, then
`cargo run -p hellofork-core --bin hellofork-dev -- --web-dist dist phone`, which prints the URL and the QR code.

## Releases

`.github/workflows/release.yml` builds the signed and notarized macOS universal app and the Windows installer with
`tauri-action` on GitHub-hosted runners, plus the updater manifest (`latest.json`) the app checks at startup.

1. Once, run `scripts/release-setup.sh` yourself on a Mac. It walks you through the Apple Developer ID certificate,
   the app-specific password for notarization and the Tauri updater key, and sets them as repo secrets (plus one
   variable, `TAURI_UPDATER_PUBKEY`) with `gh`. Nothing goes into the repo, `.env` or a chat. The updater key stays in
   `~/.tauri/hellofork-updater.key`: keep it and its password safe, or installed copies can never update again.
   In a fork, also change `REPO` at the top of the script's stages, the updater endpoint in
   `src-tauri/tauri.conf.json` (`plugins.updater.endpoints`), and `runs-on` for the `draft` and `publish` jobs in
   `release.yml` and both jobs in `ci.yml`, which use the maintainer's self-hosted runner (the build jobs already
   use GitHub-hosted runners).
2. Dry run: Actions → Release → Run workflow. Both platforms build, no release is made, and the bundles are kept as
   workflow artifacts.
3. Release: bump `version` in the root `Cargo.toml`, then push the tag `v<that version>`. The workflow refuses a tag
   that doesn't match or any missing secret, drafts the release, uploads both builds and `latest.json`, and publishes
   it once both platforms are in.

Release assets are named by Tauri's bundler, for example `HelloFork_0.1.0_universal.dmg` and
`HelloFork_0.1.0_x64-setup.exe`. The `publish` job also uploads copies without the version, `HelloFork_universal.dmg`
and `HelloFork_x64-setup.exe`, so links to `releases/latest/download/<name>` keep working from one release to the
next. The Windows installer isn't code-signed yet, so SmartScreen warns on first install.

## What to build next

Ideas, roughly in order:

1. **The MCP App version:** HelloFork inside Claude chat, on every Claude plan and on phones. The core already holds
   every piece of logic behind `Core::call`; an MCP server would expose the same methods as tools and the screens as
   the app's views.
2. **First public release:** the steps above, then a check that the Mac app opens without a Gatekeeper warning, that
   yt-dlp still runs under the hardened runtime, and that the updater finds `latest.json`.
3. **A code-signed Windows installer**, so SmartScreen stops warning.
4. **Structured step amounts:** cook mode's step text keeps the recipe's base amounts when you switch servings,
   because they're inside the Agent's prose. A step format with ingredient references and amounts would let them
   scale.
5. **Fractions everywhere:** the Box's size hints and the Order's Fill List print decimals ("0.25 oz") where the line
   label shows "¼ oz".
6. **One calorie count:** a Menu card is written before its full Recipe, so the card's calories can differ from the
   recipe page's. Update the card when the Recipe lands.
7. **More grocery services:** Instacart is the only Store service today; another one would be a new Order path in
   `crates/hellofork-core/src/order/` and its prompts.
8. **Metric units and other countries:** the recipe model and the Box are US-only (oz, lb, cup...).

## License

MIT, see [`LICENSE`](../LICENSE).
