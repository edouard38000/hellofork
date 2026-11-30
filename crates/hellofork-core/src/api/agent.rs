//! Agent service: detection, install and sign-in through each tool's official flow, the Instacart reach
//! check and the Store list. Owner: ticket #5 (Agent runner and onboarding).

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `agent.detectAll`: Finds Claude Code, Codex CLI and Gemini CLI (PATH and the usual install folders).
    pub async fn detect_agents(&self) -> Result<Vec<AgentStatus>> {
        Err(CoreError::not_built_yet("agent.detectAll"))
    }

    /// `agent.detect`: Detects one Agent: installed, version, signed in (a tiny prompt).
    pub async fn detect_agent(&self, _kind: AgentKind) -> Result<AgentStatus> {
        Err(CoreError::not_built_yet("agent.detect"))
    }

    /// `agent.install`: Runs the official install command in a visible terminal, or opens the official page.
    pub async fn install_agent(&self, _kind: AgentKind) -> Result<AgentAction> {
        Err(CoreError::not_built_yet("agent.install"))
    }

    /// `agent.signIn`: Starts the Agent's own sign-in flow. HelloFork never sees credentials.
    pub async fn sign_in_agent(&self, _kind: AgentKind) -> Result<AgentAction> {
        Err(CoreError::not_built_yet("agent.signIn"))
    }

    /// `agent.checkInstacart`: Checks whether the Agent can reach Instacart (full cart fill or list only).
    pub async fn check_instacart(&self, _kind: AgentKind) -> Result<ReachCheck> {
        Err(CoreError::not_built_yet("agent.checkInstacart"))
    }

    /// `agent.listStores`: Instacart retailers that deliver to `postal_code`, listed by the Agent.
    pub async fn list_stores(&self, _kind: AgentKind, _postal_code: String) -> Result<Vec<Store>> {
        Err(CoreError::not_built_yet("agent.listStores"))
    }
}
