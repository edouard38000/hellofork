//! The Instacart reach check (ADR-004) and the Store list.
//!
//! - Claude Code: the init event of a run lists the claude.ai connector tools; Instacart's show up as
//!   `mcp__claude_ai_Instacart__cart`, `..._retailers`, `..._search_products`. With the cart tool it can fill
//!   the cart. Without it, the person is shown how to add the connector on claude.ai.
//! - Codex CLI, Gemini CLI: a test prompt asking the Agent to list Instacart retailers with its own Instacart
//!   tool, answered as JSON.

use schemars::JsonSchema;
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use super::prompts::{INSTACART_REACH, INSTACART_RETAILERS};
use super::runner::{AgentRunner, McpServer};
use super::{claude_connector_setup, now_rfc3339, spec};
use crate::error::{CoreError, ErrorCode, Result};
use crate::types::{AgentKind, InstacartReach, ReachCheck, Store, StoreListing, StoreSource};

/// The one Claude Code tool the Store list may use: Instacart's retailers tool. The cart and product search are
/// denied ([`super::runner::claude_tool_args`]).
pub const CLAUDE_RETAILER_TOOLS: &[&str] = &["mcp__claude_ai_Instacart__retailers"];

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
    /// The ZIP code of the Instacart delivery address the tool listed stores for, when its result showed it; else
    /// null.
    address_postal_code: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct StoreAnswer {
    /// The retailer's name exactly as the tool returned it.
    name: String,
    /// Instacart's store slug ("smart-final"), only when the tool's result carried one.
    slug: Option<String>,
    logo_url: Option<String>,
    /// What the retailer mainly sells: "grocery", "wholesale_club", "pharmacy", "alcohol", "pet", "beauty",
    /// "flowers", "home", "office", "electronics", "convenience" or "other".
    kind: String,
}

/// The retailer kinds the Store list keeps: the prompt asks the Agent for one per retailer
/// (`instacart_retailers.v4`), and only these sell a week of dinners' ingredients.
pub const GROCERY_KINDS: &[&str] = &["grocery", "wholesale_club"];

/// Chains that are never grocers, by [`instacart_slug`] of their name: dropped whatever kind the Agent gave them,
/// so a mislabel can't put a drugstore on the Store list. Matches the slug or its start ("cvs" also drops
/// "cvs-pharmacy-y-mas"). Each was seen on Instacart's retailer lists.
pub const NOT_GROCERS: &[&str] = &[
    "cvs",
    "walgreens",
    "rite-aid",
    "ulta",
    "sephora",
    "petco",
    "petsmart",
    "total-wine-more",
    "bevmo",
    "the-home-depot",
    "best-buy",
    "staples",
    "office-depot",
    "1-800-flowers",
    "vitamin-shoppe",
    "gnc",
    "7-eleven",
    "party-city",
];

/// Whether a listed retailer goes on the Store list: its kind is on [`GROCERY_KINDS`] and its Store id isn't
/// one of [`NOT_GROCERS`].
pub fn is_grocer(id: &str, kind: &str) -> bool {
    let kind = kind.trim().to_lowercase().replace([' ', '-'], "_");
    GROCERY_KINDS.contains(&kind.as_str())
        && !NOT_GROCERS
            .iter()
            .any(|n| id == *n || id.strip_prefix(n).is_some_and(|rest| rest.starts_with('-')))
}

/// The first run of exactly 5 digits in `text` ("CA 94110-2201" → "94110").
fn first_zip(text: &str) -> Option<&str> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i - start == 5 {
                return Some(&text[start..i]);
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Whether `zip` is a US ZIP code: 5 digits.
pub fn is_zip(zip: &str) -> bool {
    zip.len() == 5 && zip.chars().all(|c| c.is_ascii_digit())
}

/// Instacart store slugs that don't follow [`instacart_slug`]'s rule, by that rule's slug of the name. Each was
/// checked against `https://www.instacart.com/store/<slug>/s?k=garlic` on 2026-11-30 (the rule's slug: 404).
const KNOWN_SLUGS: &[(&str, &str)] = &[
    ("sprouts-farmers-market", "sprouts"),
    ("mollie-stones-markets", "mollie-stones"),
    ("chefstore", "chef-store"),
    ("ulta-beauty", "ulta"),
    ("the-vitamin-shoppe", "vitamin-shoppe"),
    ("cardenas-markets", "cardenas"),
    ("food-4-less", "food4less"),
    ("1-800-flowers-com", "1-800-flowers"),
];

/// Instacart's store slug for a retailer name, by Instacart's own rule: accents folded, apostrophes, "!" and
/// marks like "®" dropped, every other run of non-letters a "-" ("Smart & Final" → "smart-final", "Lowe's" →
/// "lowes", "CVS®" → "cvs"), then [`KNOWN_SLUGS`] for the stores that don't follow it. The last resort when the
/// Agent's tool gives no slug: the claude.ai Instacart retailers tool returns names only. The `slug` crate
/// doesn't fit: it turns "Lowe's" into "lowe-s", a 404 on Instacart.
pub fn instacart_slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars().filter(|c| !is_mark(*c)).nfkd() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if c == '\'' || c == '!' || !c.is_ascii() {
            continue;
        } else if !s.is_empty() && !s.ends_with('-') {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-');
    KNOWN_SLUGS
        .iter()
        .find(|(rule, _)| *rule == s)
        .map_or_else(|| s.to_string(), |(_, known)| known.to_string())
}

/// Whether `c` is a trademark-like sign NFKD would spell out ("™" → "TM"): dropped like "®".
fn is_mark(c: char) -> bool {
    matches!(c, '\u{2122}' | '\u{2120}')
}

/// The Store id for one listed retailer: a known Instacart slug for its name, else the slug the Agent's tool
/// returned (when it is one and `trust_slug`), else [`instacart_slug`] of the name. Claude's slug is never
/// trusted: the claude.ai retailers tool returns names only, so any slug Claude gives was made up.
fn store_id(name: &str, slug: Option<&str>, trust_slug: bool) -> String {
    let derived = instacart_slug(name);
    if !trust_slug || KNOWN_SLUGS.iter().any(|(_, known)| *known == derived) {
        return derived;
    }
    match slug.map(str::trim) {
        Some(s) if !s.is_empty() && s.len() <= 80 && instacart_slug(s) == s => s.to_string(),
        _ => derived,
    }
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
        if kind == AgentKind::Demo {
            return Ok(super::demo::reach());
        }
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

    /// The person's Instacart grocers, listed by the Agent with its Instacart tool. The claude.ai retailers tool
    /// takes no ZIP code: it lists the stores for the account's default delivery address, so the answer carries that
    /// address's ZIP code when the tool's result showed it, and the screen says when it isn't `postal_code` (or
    /// unknown). Only grocers are kept ([`is_grocer`]). A ZIP code that isn't 5 digits is refused before any Agent
    /// run; it still goes in the prompt, for a tool that takes one.
    pub async fn list_stores(&self, kind: AgentKind, postal_code: &str) -> Result<StoreListing> {
        let zip = postal_code.trim();
        if !is_zip(zip) {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                format!("\"{postal_code}\" is not a US ZIP code (5 digits)."),
            ));
        }
        if kind == AgentKind::Demo {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                "Demo mode doesn't use Instacart: type your store's name instead.",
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
            let id = store_id(&name, s.slug.as_deref(), kind != AgentKind::Claude);
            if id.is_empty() || !is_grocer(&id, &s.kind) || stores.iter().any(|x| x.id == id) {
                continue;
            }
            stores.push(Store {
                id,
                name,
                // HTTPS only: the window's CSP (`img-src` in tauri.conf.json) loads no plain-HTTP image (ticket #140).
                logo_url: s.logo_url.filter(|u| u.starts_with("https://")),
                source: StoreSource::Instacart,
            });
        }
        Ok(StoreListing {
            stores,
            address_postal_code: answer
                .address_postal_code
                .as_deref()
                .and_then(first_zip)
                .map(str::to_string),
        })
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
    fn instacart_slugs_follow_instacart() {
        // Each checked live on instacart.com/store/<slug>/s on 2026-11-30.
        for (name, want) in [
            ("Safeway", "safeway"),
            ("Smart & Final", "smart-final"),
            ("CVS®", "cvs"),
            ("Lowe's", "lowes"),
            ("Total Wine & More", "total-wine-more"),
            ("BevMo!", "bevmo"),
            ("99 Ranch Market", "99-ranch-market"),
            ("Target: Fast Delivery", "target-fast-delivery"),
            ("Le Marché Cezanne", "le-marche-cezanne"),
            ("CVS Pharmacy y más", "cvs-pharmacy-y-mas"),
            ("Sprouts Farmers Market", "sprouts"),
            ("CHEF'STORE", "chef-store"),
            ("Raley\u{2019}s", "raleys"),
            ("Brand\u{2122} Market", "brand-market"),
        ] {
            assert_eq!(instacart_slug(name), want, "{name}");
        }
    }

    #[test]
    fn store_ids_take_a_real_slug_and_derive_the_rest() {
        assert_eq!(store_id("Costco", Some("costco"), true), "costco");
        assert_eq!(store_id("Costco", Some(" costco "), true), "costco");
        // A display name or anything not a slug isn't taken as one.
        assert_eq!(store_id("Safeway", Some("Safeway"), true), "safeway");
        assert_eq!(store_id("CVS®", Some("CVS®"), true), "cvs");
        assert_eq!(store_id("Target", Some("a/b"), true), "target");
        assert_eq!(store_id("Target", None, true), "target");
        // A known slug wins over a made-up one.
        assert_eq!(
            store_id(
                "Sprouts Farmers Market",
                Some("sprouts-farmers-market"),
                true
            ),
            "sprouts"
        );
        // Claude's tool gives names only: a slug it sends was made up, and the name decides.
        assert_eq!(
            store_id("Total Wine & More", Some("total-wine-and-more"), false),
            "total-wine-more"
        );
    }

    #[test]
    fn only_grocers_stay() {
        assert!(is_grocer("safeway", "grocery"));
        assert!(is_grocer("costco", "Wholesale club"));
        assert!(is_grocer("sprouts", " GROCERY "));
        assert!(
            !is_grocer("petco", "grocery"),
            "a known non-grocer, mislabelled"
        );
        assert!(!is_grocer("cvs-pharmacy-y-mas", "grocery"));
        assert!(is_grocer("lowes-foods", "grocery"), "a supermarket chain");
        assert!(!is_grocer("lowes", "home"));
        assert!(
            is_grocer("cvsx-market", "grocery"),
            "only whole slug parts match"
        );
        assert!(!is_grocer("kroger", "pharmacy"));
        assert!(!is_grocer("kroger", ""));
        assert!(!is_grocer("total-wine-more", "alcohol"));
    }

    #[test]
    fn first_zips() {
        assert_eq!(first_zip("94110"), Some("94110"));
        assert_eq!(first_zip("CA 94110-2201"), Some("94110"));
        assert_eq!(first_zip("123 Main St, 10001"), Some("10001"));
        assert_eq!(first_zip("941100"), None);
        assert_eq!(first_zip(""), None);
    }

    #[test]
    fn zips_are_five_digits() {
        assert!(is_zip("94110"));
        for bad in ["9411", "941100", "9411a", "", "94 10"] {
            assert!(!is_zip(bad), "{bad}");
        }
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Sprouts Farmers Market"), "sprouts-farmers-market");
        assert_eq!(slug("  H-E-B! "), "h-e-b");
    }
}
