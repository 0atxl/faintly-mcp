//! MCP protocol surface. Tools are added in Phase 1 with their versioned schemas.

use rmcp::{
    ServerHandler, handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_handler,
    tool_router,
};
use zeroxbin_cli::{
    api::ApiClient,
    crypto::{decrypt_payload, encrypt_payload, with_key_fragment},
    model::{
        CreatePasteRequest, Expiry, GetPasteResponse, MAX_CONTENT_BYTES, MAX_LANGUAGE_BYTES,
        MAX_TITLE_BYTES, PlaintextPayload,
    },
    target::Target,
};

use crate::{
    Config,
    error::{RESULT_VERSION, ToolError},
    tools::{
        ConsumePasteInput, ConsumePasteOutput, CreatePasteInput, CreatePasteOutput, ExpiryInput,
        GetPasteOutput, GetPasteResult, MAX_TARGET_BYTES, MAX_TIMESTAMP_BYTES, MAX_URL_BYTES,
        PasteTargetInput,
    },
};

#[derive(Clone, Debug)]
pub struct ZeroXbinMcp {
    config: Config,
}

impl ZeroXbinMcp {
    pub fn new(config: Config) -> Self {
        Self { config }
    }
}

#[tool_router]
impl ZeroXbinMcp {
    #[tool(description = "Create a temporary 0xbin paste.", output_schema = rmcp::handler::server::tool::schema_for_type::<CreatePasteOutput>())]
    async fn create_paste(
        &self,
        Parameters(input): Parameters<CreatePasteInput>,
    ) -> rmcp::model::CallToolResult {
        if !valid_create_input(&input) {
            return error_result(validation_error());
        }
        let result = (|| {
            let payload = PlaintextPayload::new(
                input.title.unwrap_or_default(),
                input.language.unwrap_or_default(),
                input.content,
            );
            let expiry = expiry(input.expiry);
            let encrypted = input
                .encrypt
                .then(|| encrypt_payload(&payload))
                .transpose()?;
            let request = match &encrypted {
                Some(encrypted) => CreatePasteRequest::encrypted(
                    encrypted.envelope.clone(),
                    expiry,
                    input.burn_after_read,
                ),
                None => CreatePasteRequest::plaintext(payload, expiry, input.burn_after_read),
            };
            let created = self.client()?.create(&request)?;
            let url = encrypted
                .as_ref()
                .map(|encrypted| with_key_fragment(&created.url, encrypted.key()))
                .transpose()?
                .unwrap_or(created.url);
            if !valid_create_result(&created.slug, &url, &created.expires_at) {
                return Err(CreateError::Internal);
            }
            Ok::<_, CreateError>(CreatePasteOutput {
                version: RESULT_VERSION,
                slug: created.slug,
                url,
                expires_at: created.expires_at,
                encrypted: encrypted.is_some(),
                burn_after_read: input.burn_after_read,
            })
        })();
        tool_result(result)
    }

    #[tool(description = "Retrieve an active 0xbin paste without consuming a burn paste.", output_schema = rmcp::handler::server::tool::schema_for_type::<GetPasteResult>())]
    async fn get_paste(
        &self,
        Parameters(input): Parameters<PasteTargetInput>,
    ) -> rmcp::model::CallToolResult {
        if !valid_target(&input.target) {
            return error_result(validation_error());
        }
        let result = (|| {
            let target = Target::parse(&input.target)?;
            match self.client()?.retrieve(target.slug())? {
                GetPasteResponse::Burn(confirmation) => Ok(GetPasteResult::BurnConfirmation {
                    version: RESULT_VERSION,
                    encrypted: confirmation.is_encrypted,
                    burn_after_read: true,
                }),
                GetPasteResponse::Paste(paste) => {
                    if !valid_paste_result(&paste.slug, &paste.expires_at, &paste.created_at) {
                        return Err(GetError::Internal);
                    }
                    let payload = if paste.is_encrypted {
                        let key = target.fragment_key().ok_or(GetError::Decryption)?;
                        decrypt_payload(paste.envelope.as_ref().ok_or(GetError::Decryption)?, key)
                            .map_err(|_| GetError::Decryption)?
                    } else {
                        paste.payload.clone().ok_or(GetError::Internal)?
                    };
                    Ok(GetPasteResult::Active(GetPasteOutput {
                        version: RESULT_VERSION,
                        slug: paste.slug.clone(),
                        title: payload.title,
                        language: payload.language,
                        content: payload.content,
                        encrypted: paste.is_encrypted,
                        burn_after_read: paste.burn_after_read,
                        expires_at: paste.expires_at.clone(),
                        created_at: paste.created_at.clone(),
                    }))
                }
            }
        })();
        get_tool_result(result)
    }

    #[tool(description = "Irreversibly consume a burn-after-read 0xbin paste after confirmation. For encrypted pastes, consumption destroys the ciphertext before this tool can verify the URL-fragment key.", output_schema = rmcp::handler::server::tool::schema_for_type::<ConsumePasteOutput>())]
    async fn consume_paste(
        &self,
        Parameters(input): Parameters<ConsumePasteInput>,
    ) -> rmcp::model::CallToolResult {
        if !input.confirm_destroy {
            return error_result(validation_error());
        }
        if !valid_target(&input.target) {
            return error_result(validation_error());
        }
        let result = (|| {
            let target = Target::parse(&input.target)?;
            let client = self.client()?;
            match client.retrieve(target.slug())? {
                GetPasteResponse::Burn(_) => {}
                GetPasteResponse::Paste(_) => return Err(ConsumeError::Internal),
            }
            let paste = client.consume(target.slug())?;
            if !valid_paste_result(&paste.slug, &paste.expires_at, &paste.created_at) {
                return Err(ConsumeError::Internal);
            }
            let payload = if paste.is_encrypted {
                let key = target.fragment_key().ok_or(ConsumeError::Decryption)?;
                decrypt_payload(
                    paste.envelope.as_ref().ok_or(ConsumeError::Decryption)?,
                    key,
                )
                .map_err(|_| ConsumeError::Decryption)?
            } else {
                paste.payload.clone().ok_or(ConsumeError::Internal)?
            };
            Ok(ConsumePasteOutput {
                version: RESULT_VERSION,
                slug: paste.slug,
                title: payload.title,
                language: payload.language,
                content: payload.content,
                encrypted: paste.is_encrypted,
                expires_at: paste.expires_at,
                created_at: paste.created_at,
            })
        })();
        consume_tool_result(result)
    }
}

fn valid_create_input(input: &CreatePasteInput) -> bool {
    input.content.len() <= MAX_CONTENT_BYTES
        && input
            .title
            .as_deref()
            .is_none_or(|title| title.len() <= MAX_TITLE_BYTES)
        && input
            .language
            .as_deref()
            .is_none_or(|language| language.len() <= MAX_LANGUAGE_BYTES)
}

fn valid_target(target: &str) -> bool {
    !target.is_empty() && target.len() <= MAX_TARGET_BYTES
}

fn valid_create_result(slug: &str, url: &str, expires_at: &str) -> bool {
    slug.len() <= 128 && url.len() <= MAX_URL_BYTES && expires_at.len() <= MAX_TIMESTAMP_BYTES
}

fn valid_paste_result(slug: &str, expires_at: &str, created_at: &str) -> bool {
    slug.len() <= 128
        && expires_at.len() <= MAX_TIMESTAMP_BYTES
        && created_at.len() <= MAX_TIMESTAMP_BYTES
}

fn expiry(input: ExpiryInput) -> Expiry {
    match input {
        ExpiryInput::OneHour => Expiry::OneHour,
        ExpiryInput::OneDay => Expiry::OneDay,
        ExpiryInput::ThreeDays => Expiry::ThreeDays,
    }
}

impl ZeroXbinMcp {
    fn client(&self) -> Result<ApiClient, zeroxbin_cli::api::ClientError> {
        ApiClient::new(self.config.server_url().clone())
    }
}

enum CreateError {
    Client(zeroxbin_cli::api::ClientError),
    Internal,
}

impl From<zeroxbin_cli::api::ClientError> for CreateError {
    fn from(value: zeroxbin_cli::api::ClientError) -> Self {
        Self::Client(value)
    }
}

impl From<zeroxbin_cli::crypto::EncryptionError> for CreateError {
    fn from(_: zeroxbin_cli::crypto::EncryptionError) -> Self {
        Self::Internal
    }
}

enum GetError {
    Client(zeroxbin_cli::api::ClientError),
    Target,
    Decryption,
    Internal,
}

enum ConsumeError {
    Client(zeroxbin_cli::api::ClientError),
    Target,
    Decryption,
    Internal,
}

impl From<zeroxbin_cli::api::ClientError> for ConsumeError {
    fn from(value: zeroxbin_cli::api::ClientError) -> Self {
        Self::Client(value)
    }
}

impl From<zeroxbin_cli::target::TargetError> for ConsumeError {
    fn from(_: zeroxbin_cli::target::TargetError) -> Self {
        Self::Target
    }
}

impl From<zeroxbin_cli::api::ClientError> for GetError {
    fn from(value: zeroxbin_cli::api::ClientError) -> Self {
        Self::Client(value)
    }
}

impl From<zeroxbin_cli::target::TargetError> for GetError {
    fn from(_: zeroxbin_cli::target::TargetError) -> Self {
        Self::Target
    }
}

fn tool_result(result: Result<CreatePasteOutput, CreateError>) -> CallToolResult {
    match result {
        Ok(value) => {
            CallToolResult::structured(serde_json::to_value(value).expect("serializable output"))
        }
        Err(CreateError::Client(error)) => error_result(ToolError::from(&error)),
        Err(CreateError::Internal) => error_result(ToolError::internal()),
    }
}

fn get_tool_result(result: Result<GetPasteResult, GetError>) -> CallToolResult {
    match result {
        Ok(value) => {
            CallToolResult::structured(serde_json::to_value(value).expect("serializable output"))
        }
        Err(GetError::Client(error)) => error_result(ToolError::from(&error)),
        Err(GetError::Target) => error_result(validation_error()),
        Err(GetError::Decryption) => error_result(ToolError::decryption()),
        Err(GetError::Internal) => error_result(ToolError::internal()),
    }
}

fn consume_tool_result(result: Result<ConsumePasteOutput, ConsumeError>) -> CallToolResult {
    match result {
        Ok(value) => {
            CallToolResult::structured(serde_json::to_value(value).expect("serializable output"))
        }
        Err(ConsumeError::Client(error)) => error_result(ToolError::from(&error)),
        Err(ConsumeError::Target) => error_result(validation_error()),
        Err(ConsumeError::Decryption) => error_result(ToolError::decryption()),
        Err(ConsumeError::Internal) => error_result(ToolError::internal()),
    }
}

fn validation_error() -> ToolError {
    ToolError {
        version: RESULT_VERSION,
        category: crate::error::ErrorCategory::Validation,
        request_id: None,
        retry_after_seconds: None,
    }
}

fn error_result(error: ToolError) -> CallToolResult {
    CallToolResult::structured_error(serde_json::to_value(error).expect("serializable error"))
}

#[tool_handler(name = "0xbin", version = "0.1.0")]
impl ServerHandler for ZeroXbinMcp {}
