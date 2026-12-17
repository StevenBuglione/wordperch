//! A reader's agent as the official MCP client sees WordPerch's MCP server (#268): the `rmcp` client over streamable
//! HTTP with the agent's bearer token. Use it to prove a Rust MCP endpoint works with a real client; byte-for-byte
//! comparisons with Kotlin belong in the conformance suite instead, which speaks JSON-RPC by hand.
//!
//! ```no_run
//! # async fn demo() -> anyhow::Result<()> {
//! let agent = wordperch_testkit::mcp::Agent::connect("http://127.0.0.1:8080/mcp", "wp_agent_…").await?;
//! let names: Vec<String> = agent.tools().await?.iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect();
//! let found = agent.call("search_library", serde_json::json!({"query": "river"})).await?;
//! agent.close().await;
//! # Ok(()) }
//! ```

use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{RoleClient, ServiceExt};
use serde_json::Value;

/// A connected MCP client: initialized, with the server's handshake answer kept.
pub struct Agent {
    service: RunningService<RoleClient, ()>,
}

impl std::fmt::Debug for Agent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Agent").field("server", &self.server()).finish()
    }
}

impl Agent {
    /// Connects to `url` with `Authorization: Bearer {token}` and runs the MCP handshake.
    pub async fn connect(url: &str, token: &str) -> anyhow::Result<Self> {
        // The workspace's reqwest brings no TLS provider (aws-lc-rs is refused); ring is the one, as in the server.
        #[expect(deprecated, reason = "ring is the provider the workspace allows")]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let config = StreamableHttpClientTransportConfig::with_uri(url.to_owned()).auth_header(token.to_owned());
        let transport = StreamableHttpClientTransport::from_config(config);
        let service = ().serve(transport).await?;
        Ok(Self { service })
    }

    /// The server's answer to `initialize` as JSON: `protocolVersion`, `serverInfo`, `capabilities`, `instructions`.
    pub fn server(&self) -> Value {
        let info = self.service.peer().peer_info();
        info.and_then(|info| serde_json::to_value(&*info).ok())
            .unwrap_or(Value::Null)
    }

    /// `tools/list`, every page, each tool as JSON.
    pub async fn tools(&self) -> anyhow::Result<Vec<Value>> {
        let tools = self.service.peer().list_all_tools().await?;
        Ok(tools
            .iter()
            .map(|tool| serde_json::to_value(tool).unwrap_or(Value::Null))
            .collect())
    }

    /// `tools/call` with an object of arguments; the result (`content`, `isError`, …) as JSON.
    pub async fn call(&self, name: &str, arguments: Value) -> anyhow::Result<Value> {
        let Value::Object(arguments) = arguments else {
            anyhow::bail!("a tool's arguments are an object")
        };
        let params = CallToolRequestParams::new(name.to_owned()).with_arguments(arguments);
        Ok(serde_json::to_value(self.service.peer().call_tool(params).await?)?)
    }

    /// Ends the session.
    pub async fn close(self) {
        let _ = self.service.cancel().await;
    }
}
