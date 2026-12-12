//! Local server configuration.

use std::{env, ffi::OsString};

use faintly_cli::api::{ApiClient, ClientError, DEFAULT_SERVER_URL};
use url::Url;

/// The self-hosted Faintly origin override shared with the CLI.
pub const SERVER_URL_ENV: &str = "FAINTLY_URL";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    server_url: Url,
}

impl Config {
    /// Loads the hosted default or a self-hosted origin from `FAINTLY_URL`.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_env_value(env::var_os(SERVER_URL_ENV))
    }

    fn from_env_value(value: Option<OsString>) -> Result<Self, ConfigError> {
        let value = value.unwrap_or_else(|| OsString::from(DEFAULT_SERVER_URL));
        let value = value.into_string().map_err(|_| ConfigError::NotUnicode)?;
        let server_url = Url::parse(&value).map_err(|_| ConfigError::InvalidServer)?;

        // Keep server-origin validation owned by the CLI library.
        ApiClient::new(server_url.clone()).map_err(ConfigError::from_client_error)?;

        Ok(Self { server_url })
    }

    pub fn server_url(&self) -> &Url {
        &self.server_url
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("FAINTLY_URL is not valid UTF-8")]
    NotUnicode,
    #[error("invalid Faintly server URL")]
    InvalidServer,
}

impl ConfigError {
    fn from_client_error(error: ClientError) -> Self {
        let _ = error;
        Self::InvalidServer
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{Config, ConfigError};

    #[test]
    fn defaults_to_hosted_faintly() {
        let config = Config::from_env_value(None).unwrap();
        assert_eq!(config.server_url().as_str(), "https://faintly.cv/");
    }

    #[test]
    fn accepts_a_self_hosted_origin() {
        let config =
            Config::from_env_value(Some(OsString::from("https://paste.example:8443"))).unwrap();
        assert_eq!(config.server_url().as_str(), "https://paste.example:8443/");
    }

    #[test]
    fn rejects_non_origins_using_cli_validation() {
        for value in [
            "ftp://paste.example",
            "https://user@paste.example",
            "https://paste.example/path",
            "https://paste.example?query=value",
            "https://paste.example#fragment",
        ] {
            assert_eq!(
                Config::from_env_value(Some(OsString::from(value))),
                Err(ConfigError::InvalidServer)
            );
        }
    }
}
