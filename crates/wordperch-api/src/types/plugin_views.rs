//! Wire types first used by the `plugin_views` routes.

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
pub struct PluginViewOut {
    pub plugin: String,
    pub plugin_name: String,
    pub view: String,
    /// A view from the closed component catalog (F-16, #107); clients draw it with components they already have
    /// and skip a part they don't know. Its JSON Schema is tools/plugin-kit/view.schema.json.
    pub node: PluginViewOutNode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(inline)]
pub struct PluginViewOutNode {
    pub r#type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginViews {
    pub views: Vec<PluginViewOut>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ViewActionInput {
    pub slot: ViewActionInputSlot,
    #[wire(pattern = "^[a-z0-9-]{1,40}$")]
    pub action: String,
    /// A switch's new state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub on: Option<bool>,
    /// A choice's picked value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 200)]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 512)]
    pub href: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ViewActionInputSlot {
    #[serde(rename = "home")]
    Home,
    #[serde(rename = "book_detail")]
    BookDetail,
    #[serde(rename = "settings")]
    Settings,
    #[serde(rename = "reader")]
    Reader,
}
