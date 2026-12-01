// TEST-ONLY fake AgentAdapter: Claude Code installed and signed in, the other CLIs not installed; Demo always ready.
import type { AgentAdapter, AgentKind, AgentStatus } from "../../contract";
import { type FakeStore, createFakeStore } from "../fixtures";

const LABEL: Record<AgentKind, string> = { claude: "Claude Code", codex: "Codex CLI", gemini: "Gemini CLI", demo: "Demo" };

function status(kind: AgentKind): AgentStatus {
  const installed = kind === "claude" || kind === "demo";
  return {
    kind,
    label: LABEL[kind],
    installed,
    version: kind === "claude" ? "2.4.0" : null,
    path: kind === "claude" ? "/usr/local/bin/claude" : null,
    signedIn: installed ? true : null,
    installCommand: `install ${kind}`,
    installUrl: `https://example.com/${kind}`,
    signInCommand: `${kind} login`,
    signInUrl: null,
  };
}

export function createFakeAgentAdapter(store: FakeStore = createFakeStore()): AgentAdapter {
  return {
    detectAll: async () => (["claude", "codex", "gemini"] as const).map(status),
    detect: async (kind) => status(kind),
    install: async (kind) => ({ kind, action: "install", ran: true, command: `install ${kind}`, url: null, message: `Installing ${LABEL[kind]} in a terminal window.` }),
    signIn: async (kind) => ({ kind, action: "sign_in", ran: true, command: `${kind} login`, url: null, message: `Finish signing in to ${LABEL[kind]} in the terminal window.` }),
    checkInstacart: async (kind) =>
      kind === "demo"
        ? { agent: kind, reach: "list_only", detail: "Demo mode doesn't use Instacart: Order gives you a shopping list with one Instacart search link per item.", setup: null, checkedAt: store.now() }
        : kind === "claude" && store.settings.reach ? store.settings.reach : { agent: kind, reach: "list_only", detail: `${LABEL[kind]} has no Instacart connector.`, setup: null, checkedAt: store.now() },
    listStores: async (_kind, postalCode) => ({
      stores: store.settings.store ? [store.settings.store, { id: "costco", name: "Costco", logoUrl: null, source: "instacart" }] : [],
      addressPostalCode: postalCode,
    }),
  };
}
