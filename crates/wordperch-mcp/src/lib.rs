//! WordPerch as an MCP server for a reader's own AI agents (#109, Kotlin `mcp/Mcp.kt`): JSON-RPC 2.0 over one `POST`
//! at `{base}/mcp`, stateless, with no event stream and no session. Each request carries one of the reader's agent
//! tokens ([`tokens`]) or a chat turn's token ([`turn`]) and acts as that reader.
//!
//! The protocol is written by hand to answer byte for byte as Kotlin does ([`rpc`], [`tools`]): the order of its
//! checks, its replies, the tool list and its schemas. A body nested deeper than Rust reads ([`json`]) is answered
//! as one that isn't JSON. The library work behind each tool, and the spoiler fence on book text, are the HTTP
//! crate's, which reaches the reader's library.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;
// The model types are the test client's; the server is written by hand.
use rmcp as _;

pub mod json;
pub mod origin;
pub mod rpc;
pub mod tokens;
pub mod tools;
pub mod turn;
