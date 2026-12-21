#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
mod bindings {
    wit_bindgen::generate!({
        world: "wordperch-plugin",
        path: "../../wit",
        default_bindings_module: "crate::bindings",
    });
}

use std::fmt::Write as _;

use bindings::{exports, wordperch};
use exports::wordperch::plugin::{assistants, endpoints, hooks, metadata, plugin, schedules, views};
use wordperch::plugin::types::{Access, Caller, Method};
use wordperch::plugin::{clock, log};

struct Probe;

impl plugin::Guest for Probe {
    fn start() -> Result<plugin::Contributions, String> {
        log::info("probe started");
        Ok(plugin::Contributions {
            endpoints: vec![plugin::Endpoint {
                method: Method::Get,
                path: "ping/{name}".into(),
                access: Access::Reader,
            }],
            views: Vec::new(),
            hooks: Vec::new(),
            metadata_sources: Vec::new(),
            reading_assistants: Vec::new(),
            schedules: Vec::new(),
        })
    }

    fn stop() {}
}

impl endpoints::Guest for Probe {
    fn handle(request: endpoints::Request) -> Result<endpoints::Response, String> {
        if request.method != Method::Get || request.path != "ping/{name}" {
            return Ok(endpoints::Response {
                status: 404,
                body: None,
            });
        }
        let name = request
            .path_parameters
            .iter()
            .find(|(key, _)| key == "name")
            .map(|(_, value)| value.as_str());
        let loud = request
            .query
            .iter()
            .any(|(key, values)| key == "loud" && values.iter().any(|v| v == "true"));
        let Some(name) = name else {
            return Err("no name".into());
        };
        let greeting = if loud { name.to_uppercase() } else { name.to_owned() };
        let body = format!(
            r#"{{"pong":"{}","caller":"{}","at":{}}}"#,
            escape(&greeting),
            caller(&request.caller),
            clock::now_seconds()
        );
        Ok(endpoints::Response {
            status: 200,
            body: Some(body),
        })
    }
}

fn caller(caller: &Caller) -> String {
    match (caller.role, &caller.reader_id) {
        (Access::Owner, _) => "owner".into(),
        (Access::Reader, Some(id)) => escape(id),
        (Access::Reader, None) => "reader".into(),
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

impl views::Guest for Probe {
    fn render(_view: String, _request: views::ViewRequest) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn act(_view: String, _action: views::ViewAction) -> Result<Option<String>, String> {
        Ok(None)
    }
}

impl hooks::Guest for Probe {
    fn deliver(_hook: String, _event: hooks::ReaderEvent) -> Result<(), hooks::HookFailure> {
        Err(hooks::HookFailure {
            message: "The probe takes no events.".into(),
            retry: false,
            retry_after_seconds: None,
        })
    }
}

impl metadata::Guest for Probe {
    fn lookup(_source: String, _query: metadata::BookQuery) -> Result<Vec<metadata::MetadataCandidate>, String> {
        Ok(Vec::new())
    }
}

impl assistants::Guest for Probe {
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

impl schedules::Guest for Probe {
    fn tick(_name: String) -> Result<(), String> {
        Ok(())
    }
}

#[expect(unsafe_code, reason = "wit-bindgen generates this code")]
mod component {
    use super::{Probe, bindings};

    bindings::export!(Probe);
}
