# Distribution options: a non-technical user runs the app with Claude + Instacart

Researched 2026-11-30 against primary sources (code.claude.com, claude.com/docs, support.claude.com,
modelcontextprotocol.io, Cloudflare docs). Question: what is the easiest way for a non-technical
person to run this free, open-source "meal-kit copy" with Claude and the official Instacart
connector filling their cart, at zero cost to the author, ideally on a phone?

## Fixed constraints

- **Instacart is reachable only through Claude itself.** The official connector
  (`https://fig-mcp.instacart.com/mcp`) is a directory connector; its OAuth accepts pre-approved
  clients only, so our own server or app cannot call it. Claude has to be the client that holds the
  user's Instacart session, and our code has to sit beside it in the same Claude conversation or
  Claude Code session.
- **No subscription routing.** "Anthropic does not permit third-party developers to offer Claude.ai
  login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan
  credentials on behalf of their users." The one exception: "an end user signing in to the
  unmodified Claude Code binary with their own Claude subscription."
  ([Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance))
- **Instacart connector availability.** Directory ("web") connectors "are available for all users on
  Claude, Cowork, Claude Desktop, and Claude Mobile (iOS and Android)"
  ([Use connectors](https://support.claude.com/en/articles/11176164-use-connectors-to-extend-claude-s-capabilities)).
  The everyday-life connectors launch (Instacart among them, 2026-04-23) says "Connectors are available
  on all plans, with mobile in beta" and that Claude checks with you before it purchases anything
  ([Claude blog](https://claude.com/blog/connectors-for-everyday-life)). Instacart's own note says it is
  for users in the U.S. (secondary reports; the instacart.com page geo-redirected and wasn't read).

## Answers to the side questions

| Question | Answer | Source |
|---|---|---|
| Can Claude Code run on the Free plan? | **No.** "Claude Code requires a Pro, Max, Ultra, Team, Enterprise, or Console account. The free claude.ai plan does not include Claude Code access." | [Advanced setup](https://code.claude.com/docs/en/setup) |
| How hard is installing Claude Code for a non-technical user? | Mac: paste `curl -fsSL https://claude.ai/install.sh \| bash` into Terminal; Windows: `irm https://claude.ai/install.ps1 \| iex` in PowerShell, or `winget install Anthropic.ClaudeCode`. Git for Windows is optional. A [terminal guide](https://code.claude.com/docs/en/terminal-guide) exists for first-timers. It's one pasted command, but it needs a terminal and a PATH that works ("If your shell says `claude` isn't found…"). | [Advanced setup](https://code.claude.com/docs/en/setup) |
| Does the Claude desktop app ship a usable `claude` binary? | **Not as a supported one.** The docs say Claude Code "is the **Code** tab" of the desktop app and point CLI needs to "install the Claude Code CLI". On this Mac the app downloads a private copy to `~/Library/Application Support/Claude/claude-code/<version>/<hash>/claude.app`: hashed path, not on PATH, undocumented. Don't build on it. | [Desktop docs](https://code.claude.com/docs/en/desktop); local inspection |
| Which Claude surfaces render MCP Apps? | Interactive connectors are "available in Claude on mobile, web and desktop for Free, Pro, Max, Ultra, Team, and Enterprise plans", and in Cowork. On mobile, Claude renders apps in WKWebView (iOS) / WebView (Android), with mobile layout rules for inline cards, carousels and full screen. Caveat: the support article also says "They aren't available on Claude Mobile yet", apparently about the side panel and other newer features. Test on a phone before relying on it. | [Interactive tools blog](https://claude.com/blog/interactive-tools-in-claude), [Design guidelines](https://claude.com/docs/connectors/building/mcp-apps/design-guidelines), [Support 13454812](https://support.claude.com/en/articles/13454812-use-interactive-connectors-in-claude) |
| Can a Free user add a custom connector, and how many? | **Yes, one.** Custom connectors are "available on Claude, Cowork, and Claude Desktop for Free, Pro, Max, Ultra, Team, and Enterprise", and "Free users are limited to one custom connector." Pro/Max have no stated cap. Claude connects to it from Anthropic's cloud, so it must be public. | [Custom connectors](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp) |
| Can mobile add or use connectors? | Use: yes. A connector added on web/desktop "will be available to use the next time you log in" on iOS/Android. Add: directory browsing works on mobile and installing is in beta; "Claude Desktop and web remain the primary path for custom connectors." | [Use connectors](https://support.claude.com/en/articles/11176164-use-connectors-to-extend-claude-s-capabilities) |
| One-click install for a custom connector? | Yes. A link pre-fills the Add custom connector dialog: `https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=NAME&connectorUrl=ENCODED_URL`. The user reviews it and clicks Add. | [Directory vs custom](https://claude.com/docs/connectors/building/directory-vs-custom) |
| Custom connector MCP App limits | Same runtime as directory connectors. Claude may mark the open app **Unverified**. The side panel, entry points, app tools and embedded sites "aren't available in every organization", and some need a remote server or a Verified listing. Inline/fullscreen are the baseline. | [Getting started](https://claude.com/docs/connectors/building/mcp-apps/getting-started), [Testing](https://claude.com/docs/connectors/building/testing) |
| Directory listing for our server? | Anyone on a paid plan can submit; "Free accounts can't submit." MCP connectors are scanned and listed as **Community** by default. A listing removes the Free plan's one-custom-connector cost and adds in-product discovery. | [Publish to the directory](https://claude.com/docs/directory/publish) |
| Free hosting | Cloudflare Workers Free: 100,000 requests/day, **10 ms CPU per request**, 50 subrequests, 128 MB memory, 64 MiB worker size, static assets up to 20,000 files × 25 MiB. 10 ms CPU fits an MCP server that serves tool JSON and a static UI resource; it doesn't fit heavy parsing. | [Workers limits](https://developers.cloudflare.com/workers/platform/limits/) |

## Option comparison

### 1. Tauri desktop app that spawns the user's own `claude` CLI

- **User steps:** install Claude Code (one pasted terminal command, or WinGet), run `claude` once
  to sign in, connect Instacart on claude.ai (it syncs to Claude Code), then install and open our app.
- **Plans:** Pro / Max / Ultra / Team / Enterprise only. **Not Free.**
- **Surfaces:** Mac, Windows (Linux possible). **No phone.**
- **Author cost:** zero (no server); code-signing certificates cost money if we want no Gatekeeper
  or SmartScreen warnings. Unsigned builds work but scare non-technical users.
- **Rule compliance:** OK as far as the documented exception goes: the user signs in to the
  unmodified binary themselves, and we never touch credentials. Grey area: the legal page says
  "preinstalling or running Claude Code in your products" needs the Commercial Terms. Spawning a
  user-installed CLI is the closest reading of the end-user exception, but that page doesn't cover it
  by name. **Don't bundle the binary**, don't read its tokens, and don't use the desktop app's
  private copy.
- **Build effort:** High. Tauri shell, our web UI, process management, `claude -p` output
  parsing, install-detection and onboarding screens, two OS builds, plus signing and notarisation.
- **Verdict:** works for paying desktop users only, has the most setup steps, and offers no phone path.

### 2. MCP App served by our own remote MCP server (custom connector), used beside Instacart

- **User steps:** click our install link (pre-filled "Add custom connector"), click Add; connect
  Instacart from the directory; chat "plan my week" and our recipe/meal-plan UI renders in the chat.
  Claude then calls Instacart's `search_products` / `cart` tools in the same conversation.
- **Plans:** Free (uses the user's single custom-connector slot), Pro, Max and up.
- **Surfaces:** claude.ai web and desktop; **mobile apps** can use the connector once it's added on
  web or desktop, and MCP Apps render in mobile WebViews (inline/fullscreen). Newer features (side
  panel, entry points) are web/desktop and org-gated.
- **Author cost:** zero on Cloudflare Workers Free (100k req/day, 10 ms CPU). The recipe catalogue
  goes in static assets or KV. No LLM cost: the user's own Claude does the reasoning.
- **Rule compliance:** clean. We never touch Claude credentials; the user adds a connector inside
  Anthropic's product. The server needs no auth, or its own light auth.
- **Build effort:** Medium. A TypeScript MCP server on Workers with the MCP Apps SDK
  (`registerAppTool`/`registerAppResource`), our UI as a `ui://` resource, the `ui.domain` hash,
  CSP, and mobile-safe layout. Rust-first note: the MCP Apps SDK is TS/JS, and Workers run JS or
  WASM, so TS is the practical choice here (a Rust/WASM worker would have to reimplement the SDK).
- **Upgrade path:** submit it to the directory as a Community MCP connector (needs a paid plan to
  submit, $0). Users then find it in-product, and it no longer costs a Free user's one slot.
- **Verdict:** the only option that covers Free and phone at once.

### 3. Claude Desktop Extension (`.mcpb`) with a local MCP server

- **User steps:** download the `.mcpb`, double-click it (or drag it into Claude Desktop), confirm
  the install dialog. Node is bundled ("Claude Desktop includes a built-in Node.js environment").
- **Plans:** the docs give no plan gate for local extensions; Free likely works but isn't confirmed.
- **Surfaces:** **Claude Desktop only (macOS, Windows).** No web, no mobile.
- **Author cost:** zero (GitHub Releases).
- **Rule compliance:** clean.
- **Build effort:** Low to medium (`mcpb init` / `mcpb pack`). MCP Apps can render from a local server
  (Anthropic's examples run locally), but app tools, entry points and embedded sites need a remote
  server.
- **Distribution caveat:** "Desktop extension listings in the directory are deprecated, and the
  directory no longer accepts MCPB submissions." It survives as side-loading only.
  ([MCPB docs](https://claude.com/docs/connectors/building/mcpb))
- **Verdict:** a good fallback for offline or local data, but it offers nothing a remote connector
  doesn't, and it loses phone and web.

### 4. Claude plugin / skill (chat, Cowork, Claude Code)

- **What it can carry:** skills, commands, and a reference to a remote MCP server (listed on the
  plugin's Connectors tab, so the user still adds or connects it). Agents and hooks work in Cowork
  and Claude Code only; local servers don't run in chat.
  ([Platform support](https://claude.com/docs/plugins/platform-support))
- **User steps:** Customize > Plugins > Add marketplace (`owner/repo`) or Upload plugin (zip).
  The plugin syncs to chat (web, desktop, mobile), Cowork and Claude Code.
  ([Plugins](https://claude.com/docs/plugins/overview))
- **Plans:** directory plugins show on Pro and up; Cowork is paid only. A bare **skill** zip can
  be uploaded on Free (Customize > Skills, with code execution on)
  ([Skills](https://support.claude.com/en/articles/12512180-use-skills-in-claude)).
- **Author cost:** zero (a public GitHub repo).
- **Compliance:** clean.
- **Build effort:** Low. It's a wrapper: a skill that teaches Claude our meal-plan to Instacart flow,
  pointing at the option-2 server.
- **Verdict:** a complement to option 2, not a replacement. On its own (a skill only) it has no UI
  and no recipe data beyond what the skill text holds, though it can still drive Instacart.

## Ranked recommendation: non-technical, zero cost, phone-friendly

1. **Option 2: remote MCP server + MCP App on Cloudflare Workers Free, shared as a one-click
   custom-connector link, then submitted to the directory as a Community connector.** It works on
   Free and paid plans, in claude.ai web and desktop, and on the phone after a one-time add from web.
   It costs the author $0, follows the rules, and the user installs nothing.
2. **Option 4 on top of option 2:** ship a plugin (skill + connector reference) and a Free-friendly
   skill zip, so Claude reliably runs "recipes → Instacart cart" with good prompts. It's cheap to
   add and syncs to mobile chat.
3. **Option 3 (`.mcpb`):** only if we need local-only data or offline use. It's desktop-only and has
   no directory route.
4. **Option 1 (Tauri + user's `claude` CLI):** last. It's paid-plan only, has no phone path, has the
   heaviest onboarding (terminal install), carries a terms grey area, and is the most work to build.
   Keep it only as the self-hosted power-user path that already works today (`claude -p` sees the
   claude.ai Instacart connector).

## Open checks before building

- Confirm on a real iPhone and Android phone that a custom connector's MCP App renders inline (the
  support article's "aren't available on Claude Mobile yet" line conflicts with the plan table).
- Confirm Instacart stays US-only and whether it is enabled on the Free plan in practice.
- Measure our MCP server's CPU per request against Workers Free's 10 ms. If it goes over, move recipe
  parsing to build time.
