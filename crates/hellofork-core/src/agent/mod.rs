//! The Agent runner: HelloFork's one new core piece (ticket #5).
//!
//! It runs the person's own, unmodified Agent CLI as a one-shot subprocess, prompt in, one JSON document out:
//!
//! - Claude Code: `claude -p --output-format stream-json --verbose` (the init event lists its tools, the result
//!   event carries the answer);
//! - Codex CLI: `codex exec --json --output-last-message <file> -`;
//! - Gemini CLI: `gemini -p ...`.
//!
//! The prompt goes in on stdin. When a JSON Schema is given, the answer is validated against it and, on failure,
//! the Agent gets one retry with the validation error ([`AgentRunner::run`]). Other tickets call
//! [`run_agent`] (or [`AgentRunner::run_json`] for a typed answer) with their own prompts from `prompts/`.
//!
//! Tools: a run names the only tools it should use ([`RunRequest::allowed_tools`]). For Claude Code that becomes
//! `--tools` (no built-in tool but those named, plus ToolSearch), `--allowedTools` and `--disallowedTools` (the
//! Instacart tools not named). `--allowedTools` on its own only pre-approves tools: it doesn't take the others
//! away. Codex CLI and Gemini CLI get no tool list at all; for them the prompt is the only limit.
//!
//! HelloFork never reads, stores or passes on the Agent's credentials (ADR-003): detection only runs the CLI,
//! install and sign-in only run or show each tool's official command or page. The Agent Client Protocol's
//! Claude adapter is not used (it runs through the Agent SDK, which must not run on a person's subscription).

pub mod demo;
mod detect;
mod launch;
pub mod prompts;
mod reach;
mod runner;

pub use detect::{
    Finder, bundled_claude_dirs, desktop_claude_code_roots, parse_version, usual_dirs,
};
pub use launch::{open_url, run_in_terminal, terminal_command};
pub use reach::{
    CLAUDE_RETAILER_TOOLS, instacart_slug, instacart_tools, reach_from_claude_tools, slug,
};
pub use runner::{
    AgentRunner, CLAUDE_INSTACART_TOOLS, McpServer, NO_TOOLS, RunOutput, RunRequest,
    claude_tool_args, extract_json, run_agent, schema_of,
};

use crate::error::{CoreError, ErrorCode};
use crate::types::{AgentKind, AgentStatus, ConnectorSetup};

/// What HelloFork knows about one Agent CLI: its binary and its official install and sign-in steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSpec {
    pub kind: AgentKind,
    /// "Claude Code".
    pub label: &'static str,
    /// The command name on PATH.
    pub binary: &'static str,
    /// The official install command for this OS.
    pub install_command: &'static str,
    /// The official install page.
    pub install_url: &'static str,
    /// The official sign-in command, run in a visible terminal.
    pub sign_in_command: Option<&'static str>,
    pub sign_in_url: Option<&'static str>,
    /// What to tell the person once the sign-in command is running.
    pub sign_in_message: &'static str,
}

/// The real Agents, in the order Choose Agent lists them. Demo mode ([`AgentKind::Demo`]) is not one: it has no CLI
/// to detect, install or sign in.
pub const ALL_AGENTS: [AgentKind; 3] = [AgentKind::Claude, AgentKind::Codex, AgentKind::Gemini];

/// The official steps for `kind`, from each tool's own documentation.
pub fn spec(kind: AgentKind) -> AgentSpec {
    match kind {
        AgentKind::Claude => AgentSpec {
            kind,
            label: "Claude Code",
            binary: "claude",
            install_command: if cfg!(windows) {
                "irm https://claude.ai/install.ps1 | iex"
            } else {
                "curl -fsSL https://claude.ai/install.sh | bash"
            },
            install_url: "https://code.claude.com/docs/en/setup",
            sign_in_command: Some("claude"),
            sign_in_url: Some("https://code.claude.com/docs/en/setup"),
            sign_in_message: "Claude Code opened in a terminal window. Sign in with your Claude account there \
                 (type /login if it doesn't ask), then come back and press Check again.",
        },
        AgentKind::Codex => AgentSpec {
            kind,
            label: "Codex CLI",
            binary: "codex",
            install_command: "npm install -g @openai/codex",
            install_url: "https://developers.openai.com/codex/cli",
            sign_in_command: Some("codex login"),
            sign_in_url: Some("https://developers.openai.com/codex/auth"),
            sign_in_message: "Codex opened its sign-in in a terminal window and your browser. Sign in with ChatGPT \
                 there, then come back and press Check again.",
        },
        // No CLI: never installed, signed in or run ([`AgentRunner::binary`] refuses it).
        AgentKind::Demo => AgentSpec {
            kind,
            label: "Demo",
            binary: "",
            install_command: "",
            install_url: "",
            sign_in_command: None,
            sign_in_url: None,
            sign_in_message: "Demo mode needs no sign-in.",
        },
        AgentKind::Gemini => AgentSpec {
            kind,
            label: "Gemini CLI",
            binary: "gemini",
            install_command: "npm install -g @google/gemini-cli",
            install_url: "https://github.com/google-gemini/gemini-cli",
            sign_in_command: Some("gemini"),
            sign_in_url: Some("https://github.com/google-gemini/gemini-cli#authentication-options"),
            sign_in_message: "Gemini CLI opened in a terminal window. Choose \"Login with Google\" there and finish \
                 in your browser, then come back and press Check again.",
        },
    }
}

impl AgentRunner {
    /// Installed, version and signed in, for one Agent. Never fails: what couldn't be checked stays `null`.
    pub async fn status(&self, kind: AgentKind) -> AgentStatus {
        let s = spec(kind);
        // Demo mode is always there: nothing to install, nothing to sign in, no process to run.
        if kind == AgentKind::Demo {
            return AgentStatus {
                kind,
                label: s.label.to_string(),
                installed: true,
                version: None,
                path: None,
                signed_in: Some(true),
                install_command: String::new(),
                install_url: String::new(),
                sign_in_command: None,
                sign_in_url: None,
            };
        }
        let path = self.binary(kind).ok();
        let mut status = AgentStatus {
            kind,
            label: s.label.to_string(),
            installed: path.is_some(),
            version: None,
            path: path.as_ref().map(|p| p.to_string_lossy().to_string()),
            signed_in: None,
            install_command: s.install_command.to_string(),
            install_url: s.install_url.to_string(),
            sign_in_command: s.sign_in_command.map(String::from),
            sign_in_url: s.sign_in_url.map(String::from),
        };
        if path.is_none() {
            return status;
        }
        let (version, check) = tokio::join!(self.version(kind), self.signed_in_check(kind));
        status.version = version;
        status.signed_in = match check {
            Ok(_) => Some(true),
            Err(CoreError {
                code: ErrorCode::AgentNotSignedIn,
                ..
            }) => Some(false),
            Err(_) => None,
        };
        status
    }
}

/// Where Claude users add the Instacart connector, and the steps shown on the Instacart screen.
pub fn claude_connector_setup() -> ConnectorSetup {
    ConnectorSetup {
        url: "https://claude.ai/settings/connectors".to_string(),
        steps: vec![
            "Open claude.ai's Connectors settings (the button below) and sign in with the same Claude account \
             Claude Code uses."
                .to_string(),
            "Find Instacart in the list (Browse connectors) and press Connect.".to_string(),
            "Sign in to Instacart and allow access.".to_string(),
            "Come back here and press Check again.".to_string(),
        ],
    }
}

/// Now as an RFC 3339 UTC timestamp ("2026-11-30T18:04:00Z").
pub(crate) fn now_rfc3339() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_rfc3339() {
        let t = now_rfc3339();
        assert_eq!(t.len(), 20);
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T');
    }

    #[test]
    fn every_agent_has_official_steps() {
        for kind in ALL_AGENTS {
            let s = spec(kind);
            assert!(s.install_url.starts_with("https://"));
            assert!(!s.install_command.is_empty());
            assert!(s.sign_in_command.is_some());
        }
    }
}
