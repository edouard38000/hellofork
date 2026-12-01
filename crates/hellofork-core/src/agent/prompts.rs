//! The prompts HelloFork sends to the Agent, as versioned text files in `crates/hellofork-core/prompts/`
//! (see its README). Each is compiled in, so a build always carries the prompts it was tested with.

/// One prompt file: its name, its version and its text with `{{placeholders}}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prompt {
    pub name: &'static str,
    pub version: u32,
    pub text: &'static str,
}

macro_rules! prompt {
    ($name:literal, $version:literal) => {
        Prompt {
            name: $name,
            version: $version,
            text: include_str!(concat!(
                "../../prompts/",
                $name,
                ".v",
                stringify!($version),
                ".txt"
            )),
        }
    };
}

pub const SIGNED_IN_CHECK: Prompt = prompt!("signed_in_check", 1);
pub const JSON_ONLY: Prompt = prompt!("json_only", 1);
pub const FILES: Prompt = prompt!("files", 1);
pub const JSON_RETRY: Prompt = prompt!("json_retry", 1);
pub const INSTACART_REACH: Prompt = prompt!("instacart_reach", 1);
/// v4 (ticket #62): grocers at the person's ZIP code only, each with its kind; the account address's ZIP when the
/// tool takes none.
pub const INSTACART_RETAILERS: Prompt = prompt!("instacart_retailers", 4);
/// The Order run (ticket #10): a read-only look at the cart, then the one cart write.
pub const ORDER_CART_CHECK: Prompt = prompt!("order_cart_check", 1);
pub const ORDER_FILL: Prompt = prompt!("order_fill", 1);
pub const ORDER_REPORT: Prompt = prompt!("order_report", 1);
/// v2 (ticket #57): the Plan's diet, likes and dislikes.
/// v3 (ticket #104): no photo phrase; title and subtitle name the main ingredients the card's picture is drawn from.
/// v4 (ticket #106): the Plan's goals and nutrition goals.
pub const MENU_CARDS: Prompt = prompt!("menu_cards", 4);
/// v2 (ticket #57): the Plan's diet, likes and dislikes.
/// v3 (ticket #104): no photo phrase.
/// v4 (ticket #106): the Plan's goals and nutrition goals.
pub const SWAP_CARD: Prompt = prompt!("swap_card", 4);
/// v3 (ticket #59): a short title per step and each ingredient's allergens (`contains`).
/// v4 (ticket #93): `allergens` is always [], the core decides it from the ingredients.
/// v5 (ticket #104): no photo search phrase.
pub const RECIPE: Prompt = prompt!("recipe", 5);
/// Video import (ticket #12): one video's recipe, or no recipe.
/// v2 (ticket #104): no photo phrase and no dish frame.
pub const VIDEO_IMPORT: Prompt = prompt!("video_import", 2);
/// The person's Ratings (ticket #108), added after the Menu and swap prompts once they rated a dish.
pub const RATINGS: Prompt = prompt!("ratings", 1);
/// Ticket #122: added after a Menu prompt asking for the cards a dropped rated-low dish left missing.
pub const MENU_MORE: Prompt = prompt!("menu_more", 1);

/// Every prompt this module ships (tests check each renders cleanly).
pub const ALL: &[Prompt] = &[
    SIGNED_IN_CHECK,
    JSON_ONLY,
    FILES,
    JSON_RETRY,
    INSTACART_REACH,
    INSTACART_RETAILERS,
    ORDER_CART_CHECK,
    ORDER_FILL,
    ORDER_REPORT,
    MENU_CARDS,
    SWAP_CARD,
    VIDEO_IMPORT,
    RECIPE,
    RATINGS,
    MENU_MORE,
];

impl Prompt {
    /// The text with each `{{key}}` replaced by its value. Values are inserted once, never re-scanned.
    pub fn render(&self, vars: &[(&str, &str)]) -> String {
        let mut out = String::with_capacity(self.text.len());
        let mut rest = self.text;
        while let Some(start) = rest.find("{{") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            match after.find("}}") {
                Some(end) => {
                    let key = after[..end].trim();
                    match vars.iter().find(|(k, _)| *k == key) {
                        Some((_, v)) => out.push_str(v),
                        None => out.push_str(&rest[start..start + 2 + end + 2]),
                    }
                    rest = &after[end + 2..];
                }
                None => {
                    out.push_str(&rest[start..]);
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out.trim_end().to_string()
    }

    /// The `{{placeholders}}` this prompt expects.
    pub fn placeholders(&self) -> Vec<&'static str> {
        let mut keys = Vec::new();
        let mut rest = self.text;
        while let Some(start) = rest.find("{{") {
            let after = &rest[start + 2..];
            let Some(end) = after.find("}}") else { break };
            keys.push(after[..end].trim());
            rest = &after[end + 2..];
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_fills_every_placeholder_once() {
        let s = JSON_RETRY.render(&[("error", "missing {{name}}"), ("previous", "{}")]);
        assert!(s.contains("could not be used: missing {{name}}"));
        assert!(s.contains("was:\n{}"));
        for p in ALL {
            let vars: Vec<(&str, &str)> = p.placeholders().into_iter().map(|k| (k, "X")).collect();
            let out = p.render(&vars);
            assert!(
                !out.contains("{{"),
                "{}.v{} left a placeholder",
                p.name,
                p.version
            );
            assert!(!out.is_empty());
        }
    }

    #[test]
    fn unknown_placeholders_stay() {
        assert!(INSTACART_RETAILERS.render(&[]).contains("{{postal_code}}"));
    }
}
