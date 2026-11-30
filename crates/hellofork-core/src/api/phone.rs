//! Phone companion service: the LAN server with a pairing token, and its QR code.
//! Owner: ticket #13.

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `phone.start`: Starts the Phone companion server on the local network address.
    pub async fn start_phone(&self) -> Result<Companion> {
        Err(CoreError::not_built_yet("phone.start"))
    }

    /// `phone.stop`: Stops it.
    pub async fn stop_phone(&self) -> Result<Companion> {
        Err(CoreError::not_built_yet("phone.stop"))
    }

    /// `phone.status`: Whether it runs, its URL, token and QR code.
    pub async fn phone_status(&self) -> Result<Companion> {
        Err(CoreError::not_built_yet("phone.status"))
    }
}
