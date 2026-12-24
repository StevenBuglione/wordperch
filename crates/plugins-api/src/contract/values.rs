use std::collections::HashSet;

use super::{GREETER, MINIMAL, OTHER, READER};
use crate::host::{HostError, InvalidPlugin};
use crate::library::Caller;
use crate::registry::Gate;
use crate::running::{CALL_TIMEOUT, CallError, LOOKUP_TIMEOUT, RENDER_TIMEOUT};

fn set(items: &[&str]) -> HashSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

pub fn storage_prefixes_keep_each_reader_apart() -> Result<(), String> {
    assert_eq!(Caller::ServerCode.storage_prefix().as_deref(), Some("reader/owner/"));
    assert_eq!(
        Caller::person(READER).storage_prefix().as_deref(),
        Some("reader/reader/")
    );
    assert_eq!(
        Caller::administrator(READER).storage_prefix(),
        Caller::person(READER).storage_prefix(),
        "opening administration keeps a person's own storage"
    );
    assert_eq!(Caller::Plugin.storage_prefix(), None);
    let callers = [
        Caller::ServerCode,
        Caller::person(READER),
        Caller::person(OTHER),
        Caller::person(format!("{READER}2")),
    ];
    let prefixes: Vec<String> = callers.iter().filter_map(Caller::storage_prefix).collect();
    assert_eq!(prefixes.len(), callers.len());
    for (index, prefix) in prefixes.iter().enumerate() {
        assert!(prefix.ends_with('/'), "{prefix}");
        for (other, theirs) in prefixes.iter().enumerate() {
            if index != other {
                assert!(!theirs.starts_with(prefix.as_str()), "{prefix} covers {theirs}");
            }
        }
    }
    Ok(())
}

pub fn a_gate_serves_what_the_owner_and_the_reader_chose() -> Result<(), String> {
    let open = Gate::new(true, set(&[GREETER]), HashSet::new());
    assert!(open.serves(GREETER));
    assert!(open.serves(MINIMAL));
    let closed = Gate::new(false, set(&[GREETER]), HashSet::new());
    assert!(!closed.serves(GREETER), "a registry plugin waits for the reader");
    assert!(closed.serves(MINIMAL), "a plugin from elsewhere serves everyone");
    let chosen = Gate::new(false, set(&[GREETER]), set(&[GREETER]));
    assert!(chosen.serves(GREETER));
    assert!(chosen.serves(MINIMAL));
    let empty = Gate::new(false, HashSet::new(), HashSet::new());
    assert!(empty.serves(GREETER));
    Ok(())
}

pub fn call_limits_and_errors_read_as_promised() -> Result<(), String> {
    assert!(RENDER_TIMEOUT < LOOKUP_TIMEOUT, "a view renders faster than a lookup");
    assert!(LOOKUP_TIMEOUT < CALL_TIMEOUT, "a lookup is shorter than a call");
    assert_eq!(CallError::Unavailable.to_string(), "the plugin is not running");
    assert_eq!(CallError::Timeout.to_string(), "the plugin took too long");
    assert_eq!(
        CallError::Failed("no handler".into()).to_string(),
        "the plugin failed: no handler"
    );
    let invalid = InvalidPlugin("The file is not a WebAssembly component.".into());
    assert_eq!(invalid.to_string(), "The file is not a WebAssembly component.");
    let package: HostError<String> = HostError::from(invalid);
    assert_eq!(package.to_string(), "The file is not a WebAssembly component.");
    assert_eq!(HostError::<String>::NotFound.to_string(), "no such plugin");
    assert_eq!(HostError::<String>::Invalid("Refused.".into()).to_string(), "Refused.");
    Ok(())
}
