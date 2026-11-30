// AgentAdapter: screens import `agent` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createAgentAdapter } from "./real";

export type { AgentAction, AgentAdapter, AgentKind, AgentStatus, ReachCheck, Store } from "../../contract";
export { createAgentAdapter };

export const agent = createAgentAdapter(transport);
