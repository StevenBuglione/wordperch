//! What a plugin contributes, built in [`Plugin::start`](crate::Plugin::start), and the checks the server makes on
//! it before anything runs.

use crate::manifest::{self, Manifest};
use crate::router::method_name;
use crate::{
    Access, Contributions, Destination, Endpoint, Hook, MetadataSource, Method, ReadingAssistant, Router, Schedule,
    View, ViewSlot,
};

// wit-bindgen generates the type, so it can't derive Default (its enums have none).
#[allow(clippy::derivable_impls)]
impl Default for Contributions {
    fn default() -> Self {
        Self {
            endpoints: Vec::new(),
            views: Vec::new(),
            hooks: Vec::new(),
            metadata_sources: Vec::new(),
            reading_assistants: Vec::new(),
            schedules: Vec::new(),
        }
    }
}

impl Contributions {
    /// An endpoint, answered in [`Plugin::handle`](crate::Plugin::handle).
    pub fn endpoint(mut self, method: Method, path: &str, access: Access) -> Self {
        self.endpoints.push(Endpoint {
            method,
            path: path.into(),
            access,
        });
        self
    }

    /// Every endpoint of a router.
    pub fn routes<P>(mut self, router: &Router<P>) -> Self {
        self.endpoints.extend(router.endpoints());
        self
    }

    /// A view in `slot`, rendered in [`Plugin::render`](crate::Plugin::render). Its interactive parts may name only
    /// `actions`, which run in [`Plugin::act`](crate::Plugin::act).
    pub fn view(mut self, id: &str, slot: ViewSlot, access: Access, actions: &[&str]) -> Self {
        let actions = actions.iter().map(|a| (*a).to_owned()).collect();
        self.views.push(View {
            id: id.into(),
            slot,
            access,
            actions,
        });
        self
    }

    /// A hook readers can turn on, delivered in [`Plugin::deliver`](crate::Plugin::deliver). Each event needs its
    /// `events:<kind>` permission.
    pub fn hook(mut self, id: &str, label: &str, events: &[&str]) -> Self {
        let events = events.iter().map(|e| (*e).to_owned()).collect();
        self.hooks.push(Hook {
            id: id.into(),
            label: label.into(),
            events,
        });
        self
    }

    /// A metadata source, answered in [`Plugin::lookup`](crate::Plugin::lookup). Needs `library:read`.
    pub fn metadata_source(mut self, id: &str, label: &str) -> Self {
        self.metadata_sources.push(MetadataSource {
            id: id.into(),
            label: label.into(),
        });
        self
    }

    /// A reading assistant. Needs `text:read`.
    pub fn reading_assistant(mut self, id: &str, model: &str, destination: Destination) -> Self {
        self.reading_assistants.push(ReadingAssistant {
            id: id.into(),
            model: model.into(),
            destination,
        });
        self
    }

    /// Work the server runs every `every_seconds` seconds (at least 1) in [`Plugin::tick`](crate::Plugin::tick).
    pub fn schedule(mut self, name: &str, every_seconds: u32) -> Self {
        self.schedules.push(Schedule {
            name: name.into(),
            every_seconds,
        });
        self
    }
}

/// Why the server would refuse these contributions from a plugin with this manifest, in the words of Kotlin's
/// `PluginContext.contribute`; empty when it would accept them. The server grants a plugin exactly the permissions
/// its manifest asks for.
pub fn contribution_problems(manifest: &Manifest, contributions: &Contributions) -> Vec<String> {
    let mut problems = Vec::new();
    let need = |permission: &str, what: &str, problems: &mut Vec<String>| {
        if !manifest.asks(permission) {
            problems.push(format!("{what} needs the {permission} permission."));
        }
    };
    if !contributions.metadata_sources.is_empty() {
        need(manifest::LIBRARY_READ, "A metadata source", &mut problems);
    }
    if !contributions.reading_assistants.is_empty() {
        need(manifest::TEXT_READ, "A reading assistant", &mut problems);
    }
    for (index, hook) in contributions.hooks.iter().enumerate() {
        if !word(&hook.id) {
            problems.push("A hook's id is 1 to 40 lowercase letters, digits and dashes.".into());
        }
        if hook.events.is_empty() || !hook.events.iter().all(|e| manifest::EVENT_KINDS.contains(&e.as_str())) {
            problems.push("A hook takes known events only.".into());
        }
        for kind in &hook.events {
            need(&format!("{}{kind}", manifest::EVENTS_PREFIX), "A hook", &mut problems);
        }
        if contributions.hooks[..index].iter().any(|h| h.id == hook.id) {
            problems.push(format!("The hook {} is already registered.", hook.id));
        }
    }
    for (index, view) in contributions.views.iter().enumerate() {
        if !word(&view.id) {
            problems.push("A view's id is 1 to 40 lowercase letters, digits and dashes.".into());
        }
        if view.actions.len() > 50 || !view.actions.iter().all(|a| word(a)) {
            problems
                .push("A view declares at most 50 actions, each 1 to 40 lowercase letters, digits and dashes.".into());
        }
        if contributions.views[..index].iter().any(|v| v.id == view.id) {
            problems.push(format!("The view {} is already registered.", view.id));
        }
    }
    for (index, endpoint) in contributions.endpoints.iter().enumerate() {
        if !endpoint_path(&endpoint.path) {
            problems.push("Endpoint paths are lowercase segments, with {name} placeholders.".into());
        }
        let earlier = &contributions.endpoints[..index];
        if earlier
            .iter()
            .any(|e| e.method == endpoint.method && e.path == endpoint.path)
        {
            let method = method_name(endpoint.method);
            problems.push(format!(
                "The endpoint {method} {} is already registered.",
                endpoint.path
            ));
        }
    }
    if contributions.schedules.iter().any(|s| s.every_seconds < 1) {
        problems.push("Scheduled tasks run at most once a second.".into());
    }
    problems
}

/// `[a-z0-9-]{1,40}`: a hook's or view's id, or an action.
fn word(text: &str) -> bool {
    (1..=40).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `[a-z0-9-]+(/[a-z0-9-]+|/\{[a-zA-Z]+})*`: an endpoint's declared path.
fn endpoint_path(path: &str) -> bool {
    let mut segments = path.split('/');
    let lower = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let placeholder = |s: &str| {
        s.strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .is_some_and(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphabetic()))
    };
    segments.next().is_some_and(lower) && segments.all(|s| lower(s) || placeholder(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_paths_follow_the_server() {
        for good in ["hello", "hello/{name}", "a-1/b/{x}/{Yz}"] {
            assert!(endpoint_path(good), "{good}");
        }
        for bad in ["", "Hello", "{name}", "a//b", "a/", "a/{}", "a/{b1}", "a/B"] {
            assert!(!endpoint_path(bad), "{bad}");
        }
    }
}
