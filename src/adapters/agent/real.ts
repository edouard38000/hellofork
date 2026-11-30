import type { AgentAdapter, AgentKind, Transport } from "../../contract";

/** The real AgentAdapter: each method is one core API call (ticket #5 fills the core side). */
export function createAgentAdapter(t: Transport): AgentAdapter {
  return {
    detectAll: () => t.call("agent.detectAll"),
    detect: (kind: AgentKind) => t.call("agent.detect", { kind }),
    install: (kind: AgentKind) => t.call("agent.install", { kind }),
    signIn: (kind: AgentKind) => t.call("agent.signIn", { kind }),
    checkInstacart: (kind: AgentKind) => t.call("agent.checkInstacart", { kind }),
    listStores: (kind: AgentKind, postalCode: string) => t.call("agent.listStores", { kind, postalCode }),
  };
}
