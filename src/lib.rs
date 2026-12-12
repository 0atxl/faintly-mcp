//! MCP server setup and configuration for Faintly.

pub mod config;
pub mod error;
pub mod server;
pub mod tools;

pub use config::{Config, ConfigError};
pub use server::FaintlyMcp;
