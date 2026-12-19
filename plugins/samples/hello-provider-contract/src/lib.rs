mod provider;
#[cfg(test)]
mod tests;
#[allow(
    dead_code,
    unreachable_pub,
    reason = "the SDK's text rules, shared by source: this world can't link the SDK"
)]
#[path = "../../../sdk/rust/src/text.rs"]
mod text;

wit_bindgen::generate!({
    world: "provider-plugin",
    path: "../../wit",
});

use exports::wordperch::plugin::provider::Guest;
use provider::Model;
use wordperch::plugin::provider_model;
use wordperch::plugin::provider_types::{ModelInfo, ProviderDeclaration, ProviderFailure, TaskRequest, TaskResult};

struct HostModel;

impl Model for HostModel {
    fn name(&self) -> String {
        provider_model::name()
    }

    fn ready(&self) -> bool {
        provider_model::ready()
    }

    fn complete(&self, instructions: &str, passage: &str) -> Result<String, String> {
        provider_model::complete(instructions, passage)
    }
}

struct Component;

impl Guest for Component {
    fn declaration() -> ProviderDeclaration {
        provider::declaration()
    }

    fn models(_reader: String) -> Vec<ModelInfo> {
        provider::models(&HostModel)
    }

    fn run(request: TaskRequest) -> Result<TaskResult, ProviderFailure> {
        provider::run(&HostModel, &request)
    }
}

export!(Component);
