mod provider;
#[cfg(test)]
mod tests;
#[path = "../../../sdk/rust/src/text.rs"]
pub mod text;

#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
mod bindings {
    wit_bindgen::generate!({
        world: "provider-plugin",
        path: "../../wit",
        default_bindings_module: "crate::bindings",
    });
}

use bindings::{exports, wordperch};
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

#[expect(unsafe_code, reason = "wit-bindgen generates this code")]
mod component {
    use super::{Component, bindings};

    bindings::export!(Component);
}
