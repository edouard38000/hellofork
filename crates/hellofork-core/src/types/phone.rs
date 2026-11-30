use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The Phone companion server's state, for the "Open on your phone" QR code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Companion {
    pub running: bool,
    /// "http://192.168.1.20:5175/?token=..." (the QR code encodes it).
    pub url: Option<String>,
    /// The pairing token every phone request must carry.
    pub token: Option<String>,
    /// The QR code as an SVG document.
    pub qr_svg: Option<String>,
    /// The local network address it listens on ("192.168.1.20").
    pub address: Option<String>,
    /// The addresses it can listen on, best first (private Wi-Fi or Ethernet ones before a VPN's); with several,
    /// the Phone screen lets the person pick (`phone.start` with `address`). Empty when it isn't running.
    pub addresses: Vec<String>,
}
