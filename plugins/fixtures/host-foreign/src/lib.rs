#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
mod bindings {
    wit_bindgen::generate!({
        inline: r"
            package fixture:foreign;
            interface env { get: func() -> string; }
            world foreign {
                import env;
                include wordperch:plugin/wordperch-plugin@2.0.0;
            }
        ",
        path: "../../wit",
        world: "fixture:foreign/foreign",
        generate_all,
        default_bindings_module: "crate::bindings",
    });
}

use bindings::{exports, fixture};
use exports::wordperch::plugin::{assistants, endpoints, hooks, metadata, plugin, schedules, views};
use fixture::foreign::env;

struct Foreign;

impl plugin::Guest for Foreign {
    fn start() -> Result<plugin::Contributions, String> {
        Err(env::get())
    }

    fn stop() {}
}

impl endpoints::Guest for Foreign {
    fn handle(_request: endpoints::Request) -> Result<endpoints::Response, String> {
        Err(env::get())
    }
}

impl views::Guest for Foreign {
    fn render(_view: String, _request: views::ViewRequest) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn act(_view: String, _action: views::ViewAction) -> Result<Option<String>, String> {
        Ok(None)
    }
}

impl hooks::Guest for Foreign {
    fn deliver(_hook: String, _event: hooks::ReaderEvent) -> Result<(), hooks::HookFailure> {
        Err(hooks::HookFailure {
            message: "The probe takes no events.".into(),
            retry: false,
            retry_after_seconds: None,
        })
    }
}

impl metadata::Guest for Foreign {
    fn lookup(_source: String, _query: metadata::BookQuery) -> Result<Vec<metadata::MetadataCandidate>, String> {
        Ok(Vec::new())
    }
}

impl assistants::Guest for Foreign {
    fn ready(_assistant: String) -> bool {
        false
    }

    fn study_question(_assistant: String, _passage: assistants::Passage) -> Result<assistants::Question, String> {
        Err("no assistant".into())
    }

    fn chapter_summary(
        _assistant: String,
        _passage: assistants::Passage,
        _language: String,
    ) -> Result<assistants::Summary, String> {
        Err("no assistant".into())
    }
}

impl schedules::Guest for Foreign {
    fn tick(_name: String) -> Result<(), String> {
        Ok(())
    }
}

#[expect(unsafe_code, reason = "wit-bindgen generates this code")]
mod component {
    use super::{Foreign, bindings};

    bindings::export!(Foreign);
}
