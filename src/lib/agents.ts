// The Agents' names, shared by the screens. "demo" is Demo mode (ticket #94): no AI, the bundled demo recipes.
import type { AgentKind } from "../contract";

export const AGENT_LABEL: Record<AgentKind, string> = { claude: "Claude Code", codex: "Codex CLI", gemini: "Gemini CLI", demo: "Demo" };
