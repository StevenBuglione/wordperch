use std::any::Any;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};

pub mod background_music;
pub mod backup_storage;
pub mod facts;
pub mod reading_aloud;
pub mod reading_assistant;
pub mod video;

const OPENS: &str = "The ";
const NAMES: &str = " contract: ";
const ADVISES: &str = "What to change: ";

pub type Checked = Result<(), Finding>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub contract: String,
    pub problem: String,
    pub fix: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shipped {
    pub contract: &'static str,
    pub module: &'static str,
    pub call: &'static str,
    pub example: &'static str,
}

pub const SHIPPED: [Shipped; 8] = [
    Shipped {
        contract: crate::manifest::declared::LIBRARY,
        module: "library_contract",
        call: "wordperch_plugin_library::library_contract!(scenario);",
        example: "The template `wordperch-plugin new library <name>` makes",
    },
    Shipped {
        contract: crate::manifest::declared::AGENT_HARNESS,
        module: "agent_harness_contract",
        call: "wordperch_harness::agent_harness_contract!(Translator, StandIn, include_str!(\"../plugin.json\"));",
        example: "The template `wordperch-plugin new agent-harness <name>` makes",
    },
    Shipped {
        contract: crate::manifest::READING_ALOUD,
        module: "reading_aloud_contract",
        call: "wordperch_plugin::reading_aloud_contract!(host);",
        example: "The template `wordperch-plugin new reading-aloud <name>` makes",
    },
    Shipped {
        contract: crate::manifest::VOICE_AGENT,
        module: "voice_agent_contract",
        call: "wordperch_harness::voice_agent_contract!(Translator, Service, include_str!(\"../plugin.json\"));",
        example: "The sample plugins/samples/hello-talk",
    },
    Shipped {
        contract: crate::manifest::BACKGROUND_MUSIC,
        module: "background_music_contract",
        call: "wordperch_plugin::background_music_contract!(host, stream);",
        example: "The template `wordperch-plugin new background-music <name>` makes",
    },
    Shipped {
        contract: crate::manifest::BACKUP_STORAGE,
        module: "backup_storage_contract",
        call: "wordperch_plugin::backup_storage_contract!(host);",
        example: "The template `wordperch-plugin new backup-storage <name>` makes",
    },
    Shipped {
        contract: crate::manifest::FACTS,
        module: "facts_contract",
        call: "wordperch_plugin::facts_contract!(host, question);",
        example: "The sample plugins/samples/hello-facts",
    },
    Shipped {
        contract: reading_assistant::NAME,
        module: "reading_assistant_contract",
        call: "wordperch_plugin::reading_assistant_contract!(host);",
        example: "The template `wordperch-plugin new reading-assistant <name>` makes",
    },
];

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Finding {
    pub fn new(contract: &str, problem: &str, fix: &str) -> Self {
        Self {
            contract: contract.to_owned(),
            problem: one_line(problem),
            fix: one_line(fix),
        }
    }

    pub fn all_in(output: &str) -> Vec<Self> {
        let lines: Vec<&str> = output.lines().collect();
        lines
            .windows(2)
            .filter_map(|pair| {
                let [first, second] = pair else { return None };
                let (contract, problem) = first.strip_prefix(OPENS)?.split_once(NAMES)?;
                let fix = second.strip_prefix(ADVISES)?;
                Some(Self::new(contract, problem, fix))
            })
            .collect()
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{OPENS}{}{NAMES}{}\n{ADVISES}{}",
            self.contract, self.problem, self.fix
        )
    }
}

impl std::error::Error for Finding {}

fn said(panic: &(dyn Any + Send)) -> String {
    let text = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied());
    text.unwrap_or("it gave no reason").to_owned()
}

pub fn run(contract: &str, check: impl FnOnce() -> Checked) -> Checked {
    catch_unwind(AssertUnwindSafe(check)).unwrap_or_else(|panic| {
        Err(Finding::new(
            contract,
            &format!("the plugin stopped in the middle of a call: {}", said(&*panic)),
            "Return an error instead of stopping. If the message says nothing was recorded, record that answer in the \
             test host.",
        ))
    })
}

#[doc(hidden)]
pub fn hold(contract: &str, check: impl FnOnce() -> Checked) {
    if let Err(finding) = run(contract, check) {
        crate::test_host::fail(format!("\n{finding}\n"));
    }
}
