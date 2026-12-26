use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PluginViewOut {
    pub plugin: String,
    pub plugin_name: String,
    pub view: String,
    #[wire(
        description = "A view from the closed component catalog (F-16, #107); clients draw it with components they already have and skip a part they don't know. Its JSON Schema is tools/plugin-kit/view.schema.json."
    )]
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
    #[wire(description = "A switch's new state.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub on: Option<bool>,
    #[wire(description = "A choice's picked value.")]
    #[serde(default)]
    #[wire(optional, nullable, max_length = 200)]
    pub value: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 512)]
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

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<PluginViewOut>();
    registry.include::<PluginViews>();
    registry.include::<ViewActionInput>();
}
