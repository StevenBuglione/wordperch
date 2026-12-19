use rmcp as _;
use workspace_hack as _;

pub mod json;
pub mod origin;
pub mod rpc;
pub mod tokens;
pub mod tools;
pub mod turn;

#[derive(Debug, Clone, Copy, Default)]
pub struct Mcp;
