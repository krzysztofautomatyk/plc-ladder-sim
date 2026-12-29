//! The protocol: which tools a client sees and calls.

use super::*;

impl ServerHandler for TagServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "plc-ladder-sim",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
            .with_instructions(contract::INSTRUCTIONS)
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(PROTOCOLS)
    }

    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let principal = principal_of(&context)?;
        if request.is_some_and(|page| page.cursor.is_some()) {
            return Err(ErrorData::invalid_params("unknown cursor", None));
        }
        let tools = visible_tools(&principal).cloned().collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        TOOLS.iter().find(|tool| tool.name == name).cloned()
    }

    /// The default would repeat the name of the method, of any length, in the
    /// answer.
    async fn on_custom_request(
        &self,
        _request: CustomRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<CustomResult, ErrorData> {
        let principal = principal_of(&context)?;
        self.log
            .note(Some(&principal), "unknown_method", "UNKNOWN_METHOD", "");
        Err(ErrorData::new(
            ErrorCode::METHOD_NOT_FOUND,
            "unknown method",
            None,
        ))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let principal = principal_of(&context)?;
        let correlation_id = uuid::Uuid::new_v4().to_string();
        let detail = format!("correlation={correlation_id}");
        let Some(result) = self
            .call(&principal, &request.name, request.arguments)
            .await
        else {
            self.log
                .note(Some(&principal), "unknown_tool", "UNKNOWN_TOOL", &detail);
            return Err(ErrorData::invalid_params("unknown tool", None));
        };
        let target =
            TOOLS
                .iter()
                .find(|tool| tool.name == request.name)
                .map_or("unknown_tool", |tool| match &tool.name {
                    Cow::Borrowed(name) => name,
                    Cow::Owned(_) => "unknown_tool",
                });
        let outcome = result.as_ref().map_or_else(|e| e.code(), |_| OK);
        self.log.note(Some(&principal), target, outcome, &detail);
        Ok(match result {
            Ok(value) => CallToolResult::structured(value),
            // Text only: some clients check structured content against the output
            // schema even when it is an error.
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                e.body(&correlation_id).to_string(),
            )]),
        }
        .into())
    }
}
