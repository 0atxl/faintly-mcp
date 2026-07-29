//! MCP protocol surface. Tools are added in Phase 1 with their versioned schemas.

use rmcp::{ServerHandler, tool, tool_handler, tool_router};

use crate::Config;

#[derive(Clone, Debug)]
pub struct ZeroXbinMcp {
    _config: Config,
}

impl ZeroXbinMcp {
    pub fn new(config: Config) -> Self {
        Self { _config: config }
    }
}

#[tool_router]
impl ZeroXbinMcp {
    #[tool(description = "Create a temporary 0xbin paste.", output_schema = rmcp::handler::server::tool::schema_for_type::<crate::tools::CreatePasteOutput>())]
    async fn create_paste(
        &self,
        input: rmcp::handler::server::wrapper::Parameters<crate::tools::CreatePasteInput>,
    ) -> rmcp::model::CallToolResult {
        crate::tools::create_paste_handler(input).await
    }

    #[tool(description = "Retrieve an active 0xbin paste without consuming a burn paste.", output_schema = rmcp::handler::server::tool::schema_for_type::<crate::tools::GetPasteOutput>())]
    async fn get_paste(
        &self,
        input: rmcp::handler::server::wrapper::Parameters<crate::tools::PasteTargetInput>,
    ) -> rmcp::model::CallToolResult {
        crate::tools::get_paste_handler(input).await
    }

    #[tool(description = "Irreversibly consume a burn-after-read 0xbin paste after confirmation.", output_schema = rmcp::handler::server::tool::schema_for_type::<crate::tools::ConsumePasteOutput>())]
    async fn consume_paste(
        &self,
        input: rmcp::handler::server::wrapper::Parameters<crate::tools::ConsumePasteInput>,
    ) -> rmcp::model::CallToolResult {
        crate::tools::consume_paste_handler(input).await
    }
}

#[tool_handler(name = "0xbin", version = "0.1.0")]
impl ServerHandler for ZeroXbinMcp {}
