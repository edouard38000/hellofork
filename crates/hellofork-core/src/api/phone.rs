//! Phone companion service: the LAN server with a pairing token, and its QR code.
//! Owner: ticket #13. The server itself is [`crate::companion`].

use super::Core;
use crate::error::Result;
use crate::types::*;

impl Core {
    /// `phone.start`: Starts the Phone companion server on the local network address, or on `address` (one of
    /// `Companion.addresses`) when the person picked one (already running there: its state).
    pub async fn start_phone(&self, address: Option<String>) -> Result<Companion> {
        self.companion_start(address).await
    }

    /// `phone.stop`: Stops it.
    pub async fn stop_phone(&self) -> Result<Companion> {
        self.companion_stop().await
    }

    /// `phone.status`: Whether it runs, its URL, token and QR code.
    pub async fn phone_status(&self) -> Result<Companion> {
        self.companion_status().await
    }
}
