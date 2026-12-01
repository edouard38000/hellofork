//! Agent service: detection, install and sign-in through each tool's official flow, the Instacart reach
//! check and the Store list. Owner: ticket #5 (Agent runner and onboarding). The work is in `crate::agent`.

use super::Core;
use crate::agent::{self, ALL_AGENTS, AgentRunner, spec};
use crate::error::Result;
use crate::types::*;

impl Core {
    /// The Agent runner every service uses to ask the person's Agent for something (`crate::agent`). Its runs
    /// are recorded in the store once it is open, so a restart ends any it left behind ([`crate::jobs`]).
    pub fn agent_runner(&self) -> AgentRunner {
        self.agent_runner_recording(self.store.get().cloned())
    }

    /// The runner for onboarding's checks, which can come before anything opened the store: it opens it first
    /// (when it can) so these runs are recorded too.
    async fn checks_runner(&self) -> AgentRunner {
        let _ = self.store().await;
        self.agent_runner()
    }

    /// [`Core::agent_runner`] recording its runs in `store`.
    pub(crate) fn agent_runner_recording(&self, store: Option<crate::store::Store>) -> AgentRunner {
        let finder = match &self.config().agent_dirs {
            Some(dirs) => agent::Finder::with_dirs(dirs.clone()),
            None => agent::Finder::from_env(),
        };
        AgentRunner::with_finder(finder).recording_runs_in(store)
    }

    /// `agent.detectAll`: Finds Claude Code, Codex CLI and Gemini CLI (PATH and the usual install folders).
    pub async fn detect_agents(&self) -> Result<Vec<AgentStatus>> {
        let runner = self.checks_runner().await;
        let [a, b, c] = ALL_AGENTS;
        let (a, b, c) = tokio::join!(runner.status(a), runner.status(b), runner.status(c));
        Ok(vec![a, b, c])
    }

    /// `agent.detect`: Detects one Agent: installed, version, signed in (a tiny prompt).
    pub async fn detect_agent(&self, kind: AgentKind) -> Result<AgentStatus> {
        Ok(self.checks_runner().await.status(kind).await)
    }

    /// `agent.install`: Runs the official install command in a visible terminal, or opens the official page.
    pub async fn install_agent(&self, kind: AgentKind) -> Result<AgentAction> {
        if kind == AgentKind::Demo {
            return Err(agent::demo::needs_real_agent());
        }
        let s = spec(kind);
        if in_terminal(s.install_command.to_string()).await {
            return Ok(AgentAction {
                kind,
                action: AgentActionKind::Install,
                ran: true,
                command: Some(s.install_command.to_string()),
                url: Some(s.install_url.to_string()),
                message: format!(
                    "{}'s official installer is running in a terminal window. When it says it's done, come \
                     back and press Check again.",
                    s.label
                ),
            });
        }
        agent::open_url(s.install_url)?;
        Ok(AgentAction {
            kind,
            action: AgentActionKind::Install,
            ran: false,
            command: Some(s.install_command.to_string()),
            url: Some(s.install_url.to_string()),
            message: format!(
                "We opened {}'s official install page. Run the command it shows in a terminal, then press \
                 Check again.",
                s.label
            ),
        })
    }

    /// `agent.signIn`: Starts the Agent's own sign-in flow. HelloFork never sees credentials.
    pub async fn sign_in_agent(&self, kind: AgentKind) -> Result<AgentAction> {
        let s = spec(kind);
        // The CLI must be there to sign in with it.
        let runner = self.checks_runner().await;
        let bin = runner.binary(kind)?;
        if let Some(cmd) = s.sign_in_command {
            // Start the binary we found by its full path: the terminal's PATH may not have it.
            let full = cmd.replacen(s.binary, &quote(&bin.to_string_lossy()), 1);
            if in_terminal(full).await {
                return Ok(AgentAction {
                    kind,
                    action: AgentActionKind::SignIn,
                    ran: true,
                    command: Some(cmd.to_string()),
                    url: s.sign_in_url.map(String::from),
                    message: s.sign_in_message.to_string(),
                });
            }
        }
        let url = s.sign_in_url.unwrap_or(s.install_url);
        agent::open_url(url)?;
        Ok(AgentAction {
            kind,
            action: AgentActionKind::SignIn,
            ran: false,
            command: s.sign_in_command.map(String::from),
            url: Some(url.to_string()),
            message: format!(
                "Open a terminal and run `{}` to sign in to {} with its own sign-in, then press Check again.",
                s.sign_in_command.unwrap_or(s.binary),
                s.label
            ),
        })
    }

    /// `agent.checkInstacart`: Checks whether the Agent can reach Instacart (full cart fill or list only).
    pub async fn check_instacart(&self, kind: AgentKind) -> Result<ReachCheck> {
        self.checks_runner().await.check_instacart(kind).await
    }

    /// `agent.listStores`: the person's Instacart grocers, listed by the Agent, with the ZIP code of the delivery
    /// address they deliver to when known. A ZIP code that isn't 5 digits is refused before any Agent run.
    pub async fn list_stores(&self, kind: AgentKind, postal_code: String) -> Result<StoreListing> {
        self.checks_runner()
            .await
            .list_stores(kind, &postal_code)
            .await
    }
}

/// Quotes a path for the terminal's shell: single quotes in sh/zsh, a PowerShell call (`& '...'`) on Windows.
fn quote(path: &str) -> String {
    if cfg!(windows) {
        format!("& '{}'", path.replace('\'', "''"))
    } else {
        format!("'{}'", path.replace('\'', "'\\''"))
    }
}

/// [`agent::run_in_terminal`] off the async runtime (osascript can wait on macOS's Automation prompt).
async fn in_terminal(command: String) -> bool {
    tokio::task::spawn_blocking(move || agent::run_in_terminal(&command))
        .await
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[cfg(unix)]
    #[test]
    fn paths_are_always_quoted() {
        assert_eq!(quote("/usr/bin/claude"), "'/usr/bin/claude'");
        assert_eq!(
            quote("/Users/o'neil/bin/claude"),
            "'/Users/o'\\''neil/bin/claude'"
        );
    }
}
