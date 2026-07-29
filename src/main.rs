use std::process::ExitCode;

use rmcp::{ServiceExt, transport::stdio};
use zeroxbin_mcp::{Config, ZeroXbinMcp};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("0xbin-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    let service = ZeroXbinMcp::new(config).serve(stdio()).await?;
    let cancellation = service.cancellation_token();

    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            cancellation.cancel();
        }
    });

    // `waiting` completes only after the transport has closed and cleanup has run.
    service.waiting().await?;
    Ok(())
}
