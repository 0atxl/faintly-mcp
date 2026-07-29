//! Stable, redacted MCP error translation.

use schemars::JsonSchema;
use serde::Serialize;
use zeroxbin_cli::{
    Error,
    api::{ApiFailure, ClientError},
};

pub const RESULT_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    Validation,
    NotFound,
    RateLimited,
    Network,
    Decryption,
    Service,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ToolError {
    pub version: u8,
    pub category: ErrorCategory,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_seconds: Option<u64>,
}

impl ToolError {
    pub fn internal() -> Self {
        Self::new(ErrorCategory::Internal, None)
    }

    pub fn decryption() -> Self {
        Self::new(ErrorCategory::Decryption, None)
    }

    fn new(category: ErrorCategory, failure: Option<&ApiFailure>) -> Self {
        Self {
            version: RESULT_VERSION,
            category,
            request_id: failure.and_then(|failure| safe_request_id(&failure.request_id)),
            retry_after_seconds: failure.and_then(|failure| failure.retry_after_seconds),
        }
    }
}

fn safe_request_id(value: &str) -> Option<String> {
    (value.len() <= 128 && value.is_ascii() && !value.is_empty()).then(|| value.to_owned())
}

impl From<&Error> for ToolError {
    fn from(error: &Error) -> Self {
        match error {
            Error::NotImplemented => Self::internal(),
            Error::Validation(_) | Error::Target(_) => Self::new(ErrorCategory::Validation, None),
            Error::Client(client) => Self::from(client),
        }
    }
}

impl From<&ClientError> for ToolError {
    fn from(error: &ClientError) -> Self {
        match error {
            ClientError::InvalidServer | ClientError::InvalidSlug | ClientError::Validation(_) => {
                Self::new(ErrorCategory::Validation, None)
            }
            ClientError::Timeout | ClientError::Transport => {
                Self::new(ErrorCategory::Network, None)
            }
            ClientError::Api(failure) => Self::from(failure),
            ClientError::Redirect(_)
            | ClientError::UnexpectedStatus(_)
            | ClientError::UnexpectedContentType { .. }
            | ClientError::ResponseTooLarge { .. }
            | ClientError::InvalidResponse => Self::new(ErrorCategory::Service, None),
        }
    }
}

impl From<&ApiFailure> for ToolError {
    fn from(failure: &ApiFailure) -> Self {
        let category = match failure.status {
            400 | 413 => ErrorCategory::Validation,
            404 => ErrorCategory::NotFound,
            429 => ErrorCategory::RateLimited,
            _ => ErrorCategory::Service,
        };
        Self::new(category, Some(failure))
    }
}

#[cfg(test)]
mod tests {
    use zeroxbin_cli::api::{ApiFailure, ClientError};

    use super::{ErrorCategory, ToolError};

    #[test]
    fn maps_api_errors_without_exposing_server_messages() {
        let secret = "do not expose this raw server message";
        let error = ClientError::Api(ApiFailure {
            status: 429,
            code: "rate_limited".into(),
            message: secret.into(),
            request_id: "request-123".into(),
            retry_after_seconds: Some(60),
        });
        let mapped = ToolError::from(&error);

        assert_eq!(mapped.category, ErrorCategory::RateLimited);
        assert_eq!(mapped.request_id.as_deref(), Some("request-123"));
        assert_eq!(mapped.retry_after_seconds, Some(60));
        assert!(!serde_json::to_string(&mapped).unwrap().contains(secret));
        assert!(!format!("{mapped:?}").contains(secret));
    }

    #[test]
    fn omits_oversized_request_ids() {
        let error = ClientError::Api(ApiFailure {
            status: 503,
            code: "unavailable".into(),
            message: "ignored".into(),
            request_id: "x".repeat(129),
            retry_after_seconds: None,
        });
        assert_eq!(ToolError::from(&error).request_id, None);
    }
}
