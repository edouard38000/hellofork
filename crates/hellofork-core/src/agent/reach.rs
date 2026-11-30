//! The Instacart reach check (ADR-004) and the Store list.
//!
//! - Claude Code: the init event of a run lists the claude.ai connector tools; Instacart's show up as
//!   `mcp__claude_ai_Instacart__cart`, `..._retailers`, `..._search_products`. With the cart tool it can fill
//!   the cart. Without it, the person is shown how to add the connector on claude.ai.
//! - Codex CLI, Gemini CLI: a test prompt asking the Agent to list Instacart retailers with its own Instacart
//!   tool, answered as JSON.

use schemars::JsonSchema;
use serde::Deserialize;

use super::prompts::{INSTACART_REACH, INSTACART_RETAILERS};
use super::runner::{AgentRunner, McpServer};
use super::{claude_connector_setup, now_rfc3339, spec};
use crate::error::{CoreError, ErrorCode, Result};
use crate::types::{AgentKind, InstacartReach, ReachCheck, Store, StoreSource};

/// The Claude Code tools the Store list may use without asking: Instacart's read-only ones, never the cart.
pub const CLAUDE_RETAILER_TOOLS: &[&str] = &[
    "mcp__claude_ai_Instacart__retailers",
    "mcp__claude_ai_Instacart__search_products",
];

/// The Instacart tools among `tools` (case-insensitive).
pub fn instacart_tools(tools: &[String]) -> Vec<String> {
    tools
        .iter()
        .filter(|t| t.to_lowercase().contains("instacart"))
        .cloned()
        .collect()
}

/// The tool's own name, after the `mcp__<server>__` prefix ("cart").
fn short_name(tool: &str) -> &str {
    tool.rsplit("__").next().unwrap_or(tool)
}

/// Whether Claude's init event lists the Instacart connector as still connecting (`pending`), with none of its
/// tools yet.
fn connector_pending(tools: &[String], servers: &[McpServer]) -> bool {
    instacart_tools(tools).is_empty()
        && servers.iter().any(|m| {
            m.name.to_lowercase().contains("instacart") && m.status.eq_ignore_ascii_case("pending")
        })
}

/// Claude's reach from the tools and MCP servers its init event listed.
pub fn reach_from_claude_tools(
    tools: &[String],
    servers: &[McpServer],
    checked_at: String,
) -> ReachCheck {
    let insta = instacart_tools(tools);
    let has_cart = insta
        .iter()
        .any(|t| short_name(t).to_lowercase().contains("cart"));
    let names: Vec<&str> = insta.iter().map(|t| short_name(t)).collect();
    if has_cart {
        ReachCheck {
            agent: AgentKind::Claude,
            reach: InstacartReach::FullCartFill,
            detail: format!(
                "Claude Code lists the Instacart connector's tools ({}), so it can fill your Instacart cart.",
                names.join(", ")
            ),
            setup: None,
            checked_at,
        }
    } else {
        ReachCheck {
            agent: AgentKind::Claude,
            reach: InstacartReach::ListOnly,
            detail: if let Some(server) = servers
                .iter()
                .find(|m| m.name.to_lowercase().contains("instacart"))
            {
                format!(
                    "Claude Code sees the Instacart connector, but it isn't connected ({}). Reconnect it on \
                     claude.ai, then check again.",
                    server.status
                )
            } else if insta.is_empty() {
                "Claude Code doesn't list an Instacart connector yet.".to_string()
            } else {
                format!(
                    "Claude Code lists Instacart tools ({}) but no cart tool.",
                    names.join(", ")
                )
            },
            setup: Some(claude_connector_setup()),
            checked_at,
        }
    }
}

/// What Codex and Gemini answer to the reach prompt.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ReachAnswer {
    can_reach_instacart: bool,
    tools_used: Vec<String>,
    retailers: Vec<String>,
    note: String,
}

/// What the Agent answers to the retailers prompt.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct StoresAnswer {
    stores: Vec<StoreAnswer>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct StoreAnswer {
    id: String,
    name: String,
    logo_url: Option<String>,
}

/// A Store id from a name ("Sprouts Farmers Market" → "sprouts-farmers-market").
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    s.trim_end_matches('-').to_string()
}

impl AgentRunner {
    /// Whether `kind` can reach Instacart: full cart fill or list only.
    pub async fn check_instacart(&self, kind: AgentKind) -> Result<ReachCheck> {
        if kind == AgentKind::Claude {
            let mut out = self.signed_in_check(kind).await?;
            // On a cold start the init event can list the connector as `pending`, before its tools: look once more.
            if connector_pending(&out.tools, &out.mcp_servers)
                && let Ok(again) = self.signed_in_check(kind).await
            {
                out = again;
            }
            return Ok(reach_from_claude_tools(
                &out.tools,
                &out.mcp_servers,
                now_rfc3339(),
            ));
        }
        let label = spec(kind).label;
        let prompt = INSTACART_REACH.render(&[]);
        let answer = self
            .run_json_with_timeout::<ReachAnswer>(kind, &prompt, &[], &[], self.check_timeout)
            .await;
        let (reach, detail) = match answer {
            Ok((a, _)) if a.can_reach_instacart && !a.retailers.is_empty() => (
                InstacartReach::FullCartFill,
                format!(
                    "{label} reached Instacart with {} and listed {}.",
                    a.tools_used.join(", "),
                    a.retailers.join(", ")
                ),
            ),
            Ok((a, _)) => (
                InstacartReach::ListOnly,
                format!(
                    "{label} can't reach Instacart from here{}",
                    if a.note.trim().is_empty() {
                        ".".to_string()
                    } else {
                        format!(": {}", a.note.trim())
                    }
                ),
            ),
            Err(e)
                if matches!(
                    e.code,
                    ErrorCode::AgentNotInstalled | ErrorCode::AgentNotSignedIn
                ) =>
            {
                return Err(e);
            }
            Err(e) => (
                InstacartReach::ListOnly,
                format!("{label} couldn't list Instacart retailers ({}).", e.message),
            ),
        };
        Ok(ReachCheck {
            agent: kind,
            reach,
            detail,
            setup: None,
            checked_at: now_rfc3339(),
        })
    }

    /// Instacart retailers that deliver to `postal_code`, listed by the Agent with its Instacart tool.
    pub async fn list_stores(&self, kind: AgentKind, postal_code: &str) -> Result<Vec<Store>> {
        let zip = postal_code.trim();
        if zip.len() != 5 || !zip.chars().all(|c| c.is_ascii_digit()) {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                format!("\"{postal_code}\" is not a US ZIP code (5 digits)."),
            ));
        }
        let prompt = INSTACART_RETAILERS.render(&[("postal_code", zip)]);
        let tools: &[&str] = if kind == AgentKind::Claude {
            CLAUDE_RETAILER_TOOLS
        } else {
            &[]
        };
        let (answer, _) = self
            .run_json::<StoresAnswer>(kind, &prompt, &[], tools)
            .await?;
        let mut stores: Vec<Store> = Vec::new();
        for s in answer.stores {
            let name = s.name.trim().to_string();
            if name.is_empty() {
                continue;
            }
            let id = if s.id.trim().is_empty() {
                slug(&name)
            } else {
                s.id.trim().to_string()
            };
            if stores.iter().any(|x| x.id == id) {
                continue;
            }
            stores.push(Store {
                id,
                name,
                logo_url: s
                    .logo_url
                    .filter(|u| u.starts_with("https://") || u.starts_with("http://")),
                source: StoreSource::Instacart,
            });
        }
        Ok(stores)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn claude_with_the_connector_fills_the_cart() {
        let r = reach_from_claude_tools(
            &tools(&[
                "Read",
                "mcp__claude_ai_Instacart__cart",
                "mcp__claude_ai_Instacart__retailers",
                "mcp__claude_ai_Instacart__search_products",
            ]),
            &[],
            "t".into(),
        );
        assert_eq!(r.reach, InstacartReach::FullCartFill);
        assert!(r.detail.contains("cart, retailers, search_products"));
        assert!(r.setup.is_none());
    }

    #[test]
    fn claude_without_the_connector_gets_setup_steps() {
        let r = reach_from_claude_tools(&tools(&["Read", "Bash"]), &[], "t".into());
        assert_eq!(r.reach, InstacartReach::ListOnly);
        let setup = r.setup.unwrap();
        assert!(setup.url.starts_with("https://claude.ai/"));
        assert!(setup.steps.len() >= 3);
        // "instacart" itself contains "cart": only the tool's own name counts.
        let r = reach_from_claude_tools(
            &tools(&["mcp__claude_ai_Instacart__retailers"]),
            &[],
            "t".into(),
        );
        assert_eq!(r.reach, InstacartReach::ListOnly);
    }

    #[test]
    fn claude_with_a_disconnected_connector_says_so() {
        let servers = [McpServer {
            name: "claude.ai Instacart".into(),
            status: "needs-auth".into(),
        }];
        let r = reach_from_claude_tools(&tools(&["Read"]), &servers, "t".into());
        assert_eq!(r.reach, InstacartReach::ListOnly);
        assert!(r.detail.contains("needs-auth"), "{}", r.detail);
        assert!(r.setup.is_some());
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Sprouts Farmers Market"), "sprouts-farmers-market");
        assert_eq!(slug("  H-E-B! "), "h-e-b");
    }
}
