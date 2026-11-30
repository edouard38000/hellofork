# HelloFork: prior-art research

Checked 2026-11-30 (GitHub API, crates.io, npm registry). Stars and last-push dates are as of that day. Licence fit is judged against HelloFork shipping as MIT.

## Picks

| # | Feature | Pick | Mode | Reason |
|---|---|---|---|---|
| 1 | App UI / data model to fork | None. Build the UI; borrow ideas from Mealie and Tandoor | build | Every serious recipe app is AGPL or Commons Clause, so none can be forked into an MIT app. Grocy (MIT) is a pantry tool, not a meal kit |
| 2 | Recipe model, scaling, US units | `cooklang` crate (cooklang-rs) for scaling and unit conversion, schema.org/Recipe JSON-LD as import/export format (`schema-dts` types in TS) | adopt | MIT, active, Rust, with servings scaling and a metric/US converter built in |
| 3 | Ingredient line parsing | The agent returns structured lines (qty/unit/item). For hand edits: `parse-ingredient` (npm) | adopt | MIT, maintained (Nov 2026), handles fractions and ranges. The only Rust crate (`ingredient`) has been stale since 2023 |
| 4 | yt-dlp + ffmpeg | Tauri `externalBin` sidecars with `tauri-plugin-shell` (v2); `ffmpeg-sidecar` crate for driving ffmpeg and its auto-download | adopt + wrap | Built into Tauri. ffmpeg-sidecar is MIT with 2.4M downloads. Avoid the `yt-dlp` crate (GPL-3) |
| 5 | Agent CLIs as subprocesses | Agent Client Protocol: `agent-client-protocol` Rust SDK + `claude-agent-acp`, `codex-acp`, `gemini --experimental-acp`. The ACP registry supplies install metadata | wrap | One Apache-2.0 protocol covers all three CLIs, with streaming and permission prompts. opcode/claudecodeui are AGPL (study only) |
| 6 | LAN phone companion | `axum` server inside the Tauri app, `local-ip-address` + `qrcode` crate (SVG). `mdns-sd` is optional | adopt | All MIT/Apache and current. `tauri-plugin-localhost` only binds localhost |
| 7 | Pexels / Openverse | Thin `reqwest`+`serde` client of our own (about 100 lines each) | build | No maintained Rust client. The official `pexels` npm package dates from 2022, and `@openverse/api-client` is an LGPL alpha |
| 8 | Signed macOS + Windows release, updater | `tauri-apps/tauri-action` + `tauri-plugin-updater` (2.x line) | adopt | Official. Handles notarization and signing through env vars and builds `latest.json` for the updater |
| 9 | Cook mode, wake lock, timers | Build the step UI. `react-screen-wake-lock` + `NoSleep.js` fallback on the phone, `keepawake` crate on desktop, `react-timer-hook` | adopt pieces, build UI | No reusable cook-mode component exists. Wake Lock needs a secure context, which plain-HTTP LAN pages are not, hence the NoSleep fallback |
| 10 | Agrandir lookalike | Bricolage Grotesque (first), Familjen Grotesk, Syne | adopt | OFL on Google Fonts, and they share Agrandir's wide, quirky grotesk feel |

## 1. Meal planners / recipe managers to fork

| Repo | Stars | Last push | Licence | Fit / gaps |
|---|---|---|---|---|
| mealie-recipes/mealie | 14,055 | 2026-11-30 | AGPL-3.0 | Best recipe model (schema.org-shaped), URL import, cook mode, shopping lists. Python+Vue server. **AGPL: can't fork into MIT** |
| TandoorRecipes/recipes | 8,755 | 2026-11-28 | AGPL + Commons Clause | Meal plans, shopping, step-based recipes. Django. **Licence blocks it** |
| TomBursch/kitchenowl | 3,903 | 2026-11-30 | AGPL-3.0 | Flutter grocery list + planner. **Licence blocks it** |
| grocy/grocy | 9,724 | 2026-11-29 | MIT | Pantry/stock ERP in PHP. Useful only for the pantry-split idea |
| winfunc/opcode | 22,475 | 2026-11-06 | AGPL-3.0 | Not a recipe app, but a working Tauri 2 + React skeleton (see §5) |

"meal-kit clone" repos on GitHub are all 0-star student projects (e.g. a student meal-kit clone, 2023). No Tauri or Electron recipe app with traction turned up. **Verdict:** build the UI. Use Mealie's recipe fields as a reference and our own `meal-kit-research.md` for flow.

## 2. Recipe data model, scaling, units

- **cooklang/cooklang-rs**: crate `cooklang` 0.23.0 (2026-11-28, MIT, 105k downloads; repo 127 stars). Its parser supports servings scaling, a configurable unit converter (metric/imperial) and an ingredient list merge (useful for the box total). It is also published to npm as `@cooklang/cooklang` (WASM), so the phone page can reuse it. Gap: Cooklang is a text syntax, so we store our own JSON and only use the scaling and conversion modules, or store Cooklang text as the canonical body.
- **schema.org/Recipe** (JSON-LD) works as the interchange format, matching what Mealie, Tandoor and recipe-scrapers emit. `schema-dts` (Google, Apache-2.0, 1,265 stars, 2026-11) gives TS types. Rust: `schema_org_types` (2023, stale), so hand-write serde structs instead.
- **Unit libs:** `uom` (15M downloads) is aimed at physics and is overkill. npm `convert-units` 2.3.4 is from 2018. Use cooklang's converter, plus a small table of US kitchen rules (tsp/tbsp/cup/oz/lb, "pinch").
- `hhursev/recipe-scrapers` (Python, MIT, 2,268 stars) is the reference for schema.org extraction if URL import is ever added. It isn't needed for v1.

## 3. Ingredient line parsing

| Package | Lang | Stars / dl | Last release | Licence | Notes |
|---|---|---|---|---|---|
| `parse-ingredient` (jakeboone02) | TS | 25 stars | 2026-11-17 | MIT | Fractions, ranges, unit aliases, "of" removal; siblings `numeric-quantity`, `format-quantity` (render ½, ⅓) |
| `recipe-ingredient-parser-v3` | TS | n/a | 2025-02 | MIT | Older, regex-based, less active |
| `ingredient` crate (nickysemenza) | Rust | 18 stars, 23k dl | 2023-04 (crate) | MIT | nom-based, decent, but the crate is stale. Fork it if Rust-side parsing is needed |
| strangetom/ingredient-parser | Python | 175 | 2026-11-30 | MIT | Most accurate (CRF model), but Python would mean a sidecar. Not worth it |

Since the agent already structures video recipes, parsing only matters for user edits. Use `parse-ingredient` + `format-quantity` in the UI.

## 4. yt-dlp and ffmpeg sidecars

- **Tauri built-in:** `bundle.externalBin` + `tauri-plugin-shell` `Command::sidecar()` (binaries named `name-<target-triple>`). This is the official path. Use plugin 2.x, because crates.io now also carries 3.0 alphas.
- **nathanbabcock/ffmpeg-sidecar** (548 stars, 2026-11-27, MIT, 2.4M dl): spawns ffmpeg and parses progress, frames and metadata from its output, and can **auto-download** a static ffmpeg on first run. That keeps the installer small and avoids bundling GPL ffmpeg builds.
- **boul2gom/yt-dlp** crate (191 stars, 2026-11-30): it fetches yt-dlp + ffmpeg binaries and wraps the CLI, but it is **GPL-3.0**, so it can't be linked into an MIT app. Copy the idea (download the yt-dlp release binary, which is Unlicense, to the app data dir and self-update with `yt-dlp -U`).
- `youtube_dl` crate (GyrosOfWar, 2024, MIT/Apache): JSON wrapper around the CLI and a fallback option.
- Example: mja00/tauri-yt-dlp (MIT, 2 stars), a minimal Tauri wrapper.

Gap: Instagram often needs cookies, so document `--cookies-from-browser` as opt-in.

## 5. Agent CLIs as subprocesses

| Project | Stars | Last push | Licence | How it runs agents |
|---|---|---|---|---|
| agentclientprotocol/agent-client-protocol + rust-sdk (crate 5.6.1) | 4,781 / 251 | 2026-11-26 | Apache-2.0 | JSON-RPC over stdio. Streams messages and tool calls and asks the client for permissions |
| agentclientprotocol/claude-agent-acp / codex-acp | 2,829 / 603 | 2026-11-29 | Apache-2.0 | ACP adapters for Claude Code and Codex. Gemini CLI has native `--experimental-acp` |
| agentclientprotocol/registry | 481 | 2026-11-30 | Apache-2.0 | Per-agent install/launch metadata (JSON + schema). Use it for detect/install onboarding |
| pingdotgg/t3code | 84,542 | 2026-11-30 | MIT | Electron/Node. Controls Claude Code and Codex, including from a phone. MIT, so its detection and process code can be copied with attribution |
| winfunc/opcode | 22,475 | 2026-11-06 | AGPL-3.0 | Tauri 2. `claude_binary.rs` finds `claude` across nvm, Homebrew and PATH. Read for ideas only |
| BloopAI/vibe-kanban | 28,862 | 2026-11-30 | Apache-2.0 | Rust backend running many agent CLIs. Its executor code can be reused |
| stravu/crystal (now Nimbalyst) | 3,128 | 2026-02-26 | MIT | Electron. Stale under this name |

**Pick:** ACP through the Rust SDK, one code path for all three CLIs. The permission requests map onto "approve the Instacart cart" in the UI. Fallback for one-shot jobs: `claude -p --output-format stream-json`, `codex exec --json`, `gemini -p --output-format json` via `tokio::process`. Install = `npm i -g` per the registry entry, run in a visible terminal step, never silently.

## 6. LAN phone companion

- `tokio-rs/axum` (28,050 stars, 2026-11-29, MIT) runs on Tauri's tokio runtime, binds `0.0.0.0:<port>`, serves the built phone SPA + a JSON/WebSocket API.
- `tiny-http` (1,144 stars, last push 2024-08, Apache) is the lighter option but stale.
- `tauri-plugin-localhost` binds to localhost only, so it can't serve the LAN.
- `local-ip-address` (145 stars, 38M dl, Apache/MIT) picks the LAN IP for the QR URL.
- `qrcode` crate (kennytm, 564 stars, 2026-11-19, MIT/Apache) renders an SVG QR in Rust. On the frontend the alternative is `qrcode.react` (ISC) or `qrcode` npm (MIT, 8,196 stars, 2024).
- `mdns-sd` (232 stars, 2026-11-30, Apache/MIT) can advertise `hellofork.local`. Android resolves `.local` unreliably, so QR+IP stays primary.

Gaps: plain HTTP on the LAN means no secure context on the phone (no Wake Lock, no clipboard API). Add a pairing token in the QR URL. The first bind triggers the macOS/Windows firewall prompt.

## 7. Pexels and Openverse clients

- Pexels: `pexels/pexels-javascript` (180 stars, last push 2024-06, npm 1.4.0 from 2022) is official but stale. Rust has only 1-star crates (houseme/pexels, sattva9/pexels_client).
- Openverse: `WordPress/openverse` (890 stars, MIT) is the API source. Anonymous `GET api.openverse.org/v1/images/?q=` works with rate limits, and OAuth app registration raises them. `@openverse/api-client` is 0.0.1-alpha, LGPL.
- **Build** two small `reqwest` clients in Rust with the key in the OS keychain, plus attribution fields (photographer and licence) stored with the recipe.

## 8. Release pipeline

- `tauri-apps/tauri-action` (1,635 stars, 2026-11-29, MIT) builds a macOS universal binary and Windows NSIS/MSI in a matrix and creates the GitHub Release. For notarization it reads `APPLE_CERTIFICATE`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`/`APPLE_PASSWORD`/`APPLE_TEAM_ID` (or an API key). Windows signing goes through `signCommand` (Azure Trusted Signing) or a cert thumbprint.
- `tauri-plugin-updater` 2.x (plugins-workspace, 1,850 stars, Apache/MIT): signed `latest.json` on GitHub Releases, which tauri-action generates. A minisign key pair goes in repo secrets.
- Download page: GitHub Pages reading the latest release via the GitHub API. No extra tooling needed.

## 9. Cook mode, wake lock, timers

- No reusable step-by-step cook-mode component turned up. Mealie's cook mode (AGPL) works as a UX reference only. Build it as a full-screen step carousel with big type and next/previous by swipe and keyboard.
- Wake lock: `react-screen-wake-lock` (MIT, 80 stars, 2025-04) wraps `navigator.wakeLock`. `NoSleep.js` (MIT, 2,378 stars, 2024) is the fallback for non-secure LAN pages. On desktop use the `keepawake` crate (449k dl, 2026-08) or `tauri-plugin-keepawake` (2025-01).
- Timers: `react-timer-hook` (625 stars, 2026-10, ISC). Detect durations in step text ("simmer 10 min") with a small regex, or have the agent tag them at extraction.

## 10. Fonts (Agrandir lookalikes, OFL, Google Fonts)

1. **Bricolage Grotesque**: variable width and optical size. Set wide and bold, it matches Agrandir's chunky, slightly quirky headings best.
2. **Familjen Grotesk**: a grotesk with character, close in feel at heavy weights.
3. **Syne**: wide in its bold weights. More stylised, so better for display-only use.

Body text: any neutral OFL sans (e.g. Source Sans 3, which is close to a meal-kit service's body face).
