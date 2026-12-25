use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::problem::Problem;
use crate::setup::Need;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connect {
    pub address: String,
    pub name: String,
    pub waits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AgentAccess {
    #[schemars(description = "The server this access is for.")]
    pub server: String,
    #[schemars(description = "What the admin sees in the app.")]
    pub name: String,
    #[schemars(description = "Whether an admin has approved it.")]
    pub approved: bool,
    #[schemars(description = "When the access ends, in Unix seconds. An admin can end it sooner.")]
    pub ends_at: Option<i64>,
    #[schemars(description = "What a person has to do now.")]
    pub person: Option<Need>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Call {
    pub address: String,
    pub method: String,
    pub path: String,
    pub body: Option<Value>,
}

impl fmt::Debug for Call {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Call")
            .field("address", &self.address)
            .field("method", &self.method)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerReply {
    #[schemars(description = "The HTTP status the server answered with.")]
    pub status: u16,
    #[schemars(description = "What the server answered, as its own API describes it. Null when it sent nothing.")]
    pub reply: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Forgotten {
    pub server: String,
    #[schemars(description = "Whether this computer held access to that server.")]
    pub forgotten: bool,
}

pub trait Agent {
    fn connect(&self, request: &Connect, needs: &dyn Fn(&Need)) -> Result<AgentAccess, Problem>;
    fn call(&self, call: &Call) -> Result<ServerReply, Problem>;
    fn forget(&self, address: &str) -> Result<Forgotten, Problem>;
}
