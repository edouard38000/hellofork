use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Store, Timestamp};

/// The AI command line the person already uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    /// Claude Code (`claude`).
    Claude,
    /// Codex CLI (`codex`).
    Codex,
    /// Gemini CLI (`gemini`).
    Gemini,
    /// Demo mode: no Agent CLI. The core answers from the demo recipe set bundled with the app
    /// (`hellofork_core::agent::demo`); no Instacart, Order is the Store list.
    Demo,
}

/// What detection found for one Agent. HelloFork never sees credentials: install and sign-in only run or show
/// the tool's own official command or page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    pub kind: AgentKind,
    /// "Claude Code".
    pub label: String,
    pub installed: bool,
    pub version: Option<String>,
    /// Where the binary was found.
    pub path: Option<String>,
    /// `null` when not installed or not checked yet.
    pub signed_in: Option<bool>,
    /// The official install command ("npm install -g @anthropic-ai/claude-code").
    pub install_command: String,
    /// The official install page.
    pub install_url: String,
    /// The official sign-in command, when the tool has one.
    pub sign_in_command: Option<String>,
    pub sign_in_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentActionKind {
    Install,
    SignIn,
}

/// What `agent.install` / `agent.signIn` did: ran the official command in a visible terminal, or opened the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AgentAction {
    pub kind: AgentKind,
    pub action: AgentActionKind,
    /// True when HelloFork started the command (in a terminal window the person sees).
    pub ran: bool,
    pub command: Option<String>,
    pub url: Option<String>,
    /// What to tell the person next ("Finish signing in in the terminal, then press Check again").
    pub message: String,
}

/// Whether the Agent can reach Instacart (ADR-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InstacartReach {
    /// The Agent fills the Instacart cart.
    FullCartFill,
    /// Order gives a Store list with Instacart search links.
    ListOnly,
}

/// Steps to connect Instacart to the Agent (Claude: add the claude.ai Instacart connector).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorSetup {
    pub url: String,
    pub steps: Vec<String>,
}

/// `agent.listStores`' answer: the grocers the Agent's Instacart tool listed and, when its result showed it, the ZIP
/// code of the Instacart delivery address they deliver to (the claude.ai tool lists stores for the account's default
/// address and takes no ZIP code).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StoreListing {
    pub stores: Vec<Store>,
    /// The delivery address's 5-digit ZIP code, or null when the tool's result didn't show it.
    pub address_postal_code: Option<String>,
}

/// The Instacart reach check's result, saved in Settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReachCheck {
    pub agent: AgentKind,
    pub reach: InstacartReach,
    /// What was seen, in plain words ("Claude listed Instacart's cart, retailers and search tools").
    pub detail: String,
    /// How to get full cart fill, when `reach` is `list_only` and the Agent can be connected.
    pub setup: Option<ConnectorSetup>,
    pub checked_at: Timestamp,
}
