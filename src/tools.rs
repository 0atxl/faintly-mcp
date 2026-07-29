//! Versioned MCP tool schemas and Phase 1 registration stubs.
//!
//! Actual 0xbin requests begin in Phase 2. These handlers deliberately return a
//! stable, structured internal error rather than inventing a partial protocol.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::{ErrorCategory, RESULT_VERSION, ToolError};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePasteInput {
    /// Text to share. Plaintext is unlisted, not private; use encryption for secrets.
    pub content: String,
    pub title: Option<String>,
    pub language: Option<String>,
    #[serde(default = "default_expiry")]
    pub expiry: ExpiryInput,
    #[serde(default)]
    pub burn_after_read: bool,
    #[serde(default)]
    pub encrypt: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ExpiryInput {
    #[serde(rename = "1h")]
    OneHour,
    #[serde(rename = "24h")]
    OneDay,
    #[serde(rename = "72h")]
    ThreeDays,
}

fn default_expiry() -> ExpiryInput {
    ExpiryInput::OneDay
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasteTargetInput {
    /// A lowercase 0xbin slug or a complete sharing URL.
    pub target: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConsumePasteInput {
    /// A lowercase 0xbin slug or a complete sharing URL.
    pub target: String,
    /// Must be true before a burn paste can be irreversibly consumed.
    pub confirm_destroy: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct CreatePasteOutput {
    pub version: u8,
    pub slug: String,
    pub url: String,
    pub expires_at: String,
    pub encrypted: bool,
    pub burn_after_read: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct GetPasteOutput {
    pub version: u8,
    pub slug: String,
    pub title: String,
    pub language: String,
    pub content: String,
    pub encrypted: bool,
    pub burn_after_read: bool,
    pub expires_at: String,
    pub created_at: String,
}

#[derive(Serialize, JsonSchema)]
pub struct ConsumePasteOutput {
    pub version: u8,
    pub slug: String,
    pub title: String,
    pub language: String,
    pub content: String,
    pub encrypted: bool,
    pub expires_at: String,
    pub created_at: String,
}

pub(crate) fn unavailable() -> CallToolResult {
    let error = ToolError::internal();
    debug_assert_eq!(error.category, ErrorCategory::Internal);
    CallToolResult::structured_error(
        serde_json::to_value(error).expect("ToolError is serializable"),
    )
}

pub(crate) async fn create_paste_handler(
    Parameters(_input): Parameters<CreatePasteInput>,
) -> CallToolResult {
    unavailable()
}

pub(crate) async fn get_paste_handler(
    Parameters(_input): Parameters<PasteTargetInput>,
) -> CallToolResult {
    unavailable()
}

pub(crate) async fn consume_paste_handler(
    Parameters(_input): Parameters<ConsumePasteInput>,
) -> CallToolResult {
    unavailable()
}

// Phase 2 replaces these handlers with typed CLI calls; keeping this constant
// referenced makes the schema-version requirement explicit at the boundary.
const _: u8 = RESULT_VERSION;
