//! The one error every core API method returns. It crosses the transport as `{ "code": ..., "message": ... }`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The method is in the contract but its ticket hasn't filled it in yet.
    NotBuiltYet,
    /// No such method.
    UnknownMethod,
    /// The arguments don't match the method's parameters.
    InvalidArgs,
    NotFound,
    /// The request is understood but not allowed now (e.g. picking more than the Plan allows).
    Invalid,
    AgentNotInstalled,
    AgentNotSignedIn,
    /// The Agent ran but its answer was unusable (after the one retry).
    AgentFailed,
    /// An outside service (Pexels, Openverse, Instacart through the Agent, yt-dlp, ffmpeg) failed.
    Upstream,
    /// The Phone companion refused the request (missing or wrong pairing token), or the method is desktop-only.
    Unauthorized,
    Internal,
}

/// A core API error: a code the front end can branch on, and a message for people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, thiserror::Error)]
#[error("{message}")]
pub struct CoreError {
    pub code: ErrorCode,
    pub message: String,
}

pub type Result<T, E = CoreError> = std::result::Result<T, E>;

impl CoreError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// The stub every contract method returns until its ticket fills it in.
    pub fn not_built_yet(method: &str) -> Self {
        Self::new(ErrorCode::NotBuiltYet, format!("{method} is not built yet"))
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        Self::internal(format!("json: {e}"))
    }
}
