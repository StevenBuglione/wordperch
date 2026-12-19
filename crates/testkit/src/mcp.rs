use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{RoleClient, ServiceExt};
use serde_json::Value;

pub struct Agent {
    service: RunningService<RoleClient, ()>,
}

impl std::fmt::Debug for Agent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Agent").field("server", &self.server()).finish()
    }
}

impl Agent {
    pub async fn connect(url: &str, token: &str) -> anyhow::Result<Self> {
        #[expect(deprecated, reason = "ring is the provider the workspace allows")]
        let provider = rustls::crypto::ring::default_provider();
        drop(provider.install_default());
        let config = StreamableHttpClientTransportConfig::with_uri(url.to_owned()).auth_header(token.to_owned());
        let transport = StreamableHttpClientTransport::from_config(config);
        let service = ().serve(transport).await?;
        Ok(Self { service })
    }

    pub fn server(&self) -> Value {
        let info = self.service.peer().peer_info();
        info.and_then(|info| serde_json::to_value(&*info).ok())
            .unwrap_or(Value::Null)
    }

    pub async fn tools(&self) -> anyhow::Result<Vec<Value>> {
        let tools = self.service.peer().list_all_tools().await?;
        Ok(tools
            .iter()
            .map(|tool| serde_json::to_value(tool).unwrap_or(Value::Null))
            .collect())
    }

    pub async fn call(&self, name: &str, arguments: Value) -> anyhow::Result<Value> {
        let Value::Object(arguments) = arguments else {
            anyhow::bail!("a tool's arguments are an object")
        };
        let params = CallToolRequestParams::new(name.to_owned()).with_arguments(arguments);
        Ok(serde_json::to_value(self.service.peer().call_tool(params).await?)?)
    }

    pub async fn close(self) {
        drop(self.service.cancel().await);
    }
}
