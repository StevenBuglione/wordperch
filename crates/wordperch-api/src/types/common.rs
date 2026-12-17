//! Wire types first used by the `common` routes.

#![allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "each area uses the types of the others"
)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Error {
    pub code: String,
}

/// What a device decrypts from a pushed message (RFC 8291, aes128gcm). The relay never carries one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PushMessage {
    pub id: String,
    pub kind: PushMessageKind,
    pub title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[wire(format = "int64")]
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum PushMessageKind {
    #[serde(rename = "book")]
    Book,
    #[serde(rename = "books")]
    Books,
    #[serde(rename = "xray")]
    Xray,
    #[serde(rename = "admin")]
    Admin,
    #[serde(rename = "inbox")]
    Inbox,
    #[serde(rename = "test")]
    Test,
}
