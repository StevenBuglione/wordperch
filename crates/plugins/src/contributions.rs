use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use wordperch_plugins_api::types::{Contributions, Method, ViewSlot};

use crate::manifest::{EVENT_KINDS, EVENTS_PREFIX, LIBRARY_READ, TEXT_READ};

static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[a-z0-9-]{1,40}$").unwrap_or_else(|_| unreachable!("the pattern is valid")));
static PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z0-9-]+(/[a-z0-9-]+|/\{[a-zA-Z]+\})*$").unwrap_or_else(|_| unreachable!("the pattern is valid"))
});

pub fn method_name(method: Method) -> &'static str {
    match method {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Put => "PUT",
        Method::Delete => "DELETE",
    }
}

fn require(granted: &BTreeSet<String>, permission: &str) -> Result<(), String> {
    if granted.contains(permission) {
        Ok(())
    } else {
        Err(format!("The owner has not granted '{permission}'."))
    }
}

pub fn check(contributions: &Contributions, granted: &BTreeSet<String>) -> Result<(), String> {
    if !contributions.metadata_sources.is_empty() {
        require(granted, LIBRARY_READ)?;
    }
    if !contributions.reading_assistants.is_empty() {
        require(granted, TEXT_READ)?;
    }
    let mut endpoints = HashSet::new();
    for endpoint in &contributions.endpoints {
        if !PATH.is_match(&endpoint.path) {
            return Err("Endpoint paths are lowercase segments, with {name} placeholders.".into());
        }
        if !endpoints.insert((method_name(endpoint.method), endpoint.path.as_str())) {
            let method = method_name(endpoint.method);
            return Err(format!(
                "The endpoint {method} {} is already registered.",
                endpoint.path
            ));
        }
    }
    let mut views = HashSet::new();
    for view in &contributions.views {
        if !WORD.is_match(&view.id) {
            return Err("A view's id is 1 to 40 lowercase letters, digits and dashes.".into());
        }
        if view.actions.len() > 50 || !view.actions.iter().all(|action| WORD.is_match(action)) {
            return Err(
                "A view declares at most 50 actions, each 1 to 40 lowercase letters, digits and dashes.".into(),
            );
        }
        if !views.insert(view.id.as_str()) {
            return Err(format!("The view {} is already registered.", view.id));
        }
    }
    let mut hooks = HashSet::new();
    for hook in &contributions.hooks {
        if !WORD.is_match(&hook.id) {
            return Err("A hook's id is 1 to 40 lowercase letters, digits and dashes.".into());
        }
        if hook.events.is_empty() || !hook.events.iter().all(|kind| EVENT_KINDS.contains(&kind.as_str())) {
            return Err("A hook takes known events only.".into());
        }
        for kind in &hook.events {
            require(granted, &format!("{EVENTS_PREFIX}{kind}"))?;
        }
        if !hooks.insert(hook.id.as_str()) {
            return Err(format!("The hook {} is already registered.", hook.id));
        }
    }
    if contributions
        .schedules
        .iter()
        .any(|schedule| schedule.every_seconds < 1)
    {
        return Err("Scheduled tasks run at most once a second.".into());
    }
    Ok(())
}

pub fn apart_from_the_book(contributions: &Contributions) -> Result<(), String> {
    let on_a_book = |slot| matches!(slot, ViewSlot::BookDetail | ViewSlot::Reader);
    if contributions.views.iter().any(|view| on_a_book(view.slot)) {
        return Err(
            "A music or video plugin has no views on a book or in the reader, because it never learns what is read."
                .into(),
        );
    }
    Ok(())
}

pub fn count(contributions: &Contributions) -> usize {
    contributions.endpoints.len()
        + contributions.views.len()
        + contributions.hooks.len()
        + contributions.metadata_sources.len()
        + contributions.reading_assistants.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordperch_plugins_api::types::{Access, Endpoint, Hook, MetadataSource, Schedule, View};

    fn empty() -> Contributions {
        Contributions {
            endpoints: Vec::new(),
            views: Vec::new(),
            hooks: Vec::new(),
            metadata_sources: Vec::new(),
            reading_assistants: Vec::new(),
            schedules: Vec::new(),
        }
    }

    fn granted(permissions: &[&str]) -> BTreeSet<String> {
        permissions.iter().map(|p| (*p).to_owned()).collect()
    }

    fn endpoint(path: &str) -> Endpoint {
        Endpoint {
            method: Method::Get,
            path: path.into(),
            access: Access::Reader,
        }
    }

    fn view(id: &str, actions: Vec<String>) -> View {
        View {
            id: id.into(),
            slot: ViewSlot::Home,
            access: Access::Reader,
            actions,
        }
    }

    fn hook(id: &str, events: &[&str]) -> Hook {
        Hook {
            id: id.into(),
            label: "Hook".into(),
            events: events.iter().map(|e| (*e).to_owned()).collect(),
        }
    }

    fn problem(contributions: impl std::borrow::Borrow<Contributions>, permissions: &[&str]) -> Option<String> {
        check(contributions.borrow(), &granted(permissions)).err()
    }

    #[test]
    fn endpoints_and_views_have_their_reasons() {
        assert_eq!(problem(empty(), &[]), None);
        let fine = Contributions {
            endpoints: vec![endpoint("hello/{name}"), endpoint("a-b/c")],
            ..empty()
        };
        assert_eq!(problem(fine, &[]), None);
        let upper = Contributions {
            endpoints: vec![endpoint("Hello")],
            ..empty()
        };
        assert_eq!(
            problem(upper, &[]).as_deref(),
            Some("Endpoint paths are lowercase segments, with {name} placeholders.")
        );
        let twice = Contributions {
            endpoints: vec![endpoint("a"), endpoint("a")],
            ..empty()
        };
        assert_eq!(
            problem(twice, &[]).as_deref(),
            Some("The endpoint GET a is already registered.")
        );
        let id = Contributions {
            views: vec![view("a_b", vec![])],
            ..empty()
        };
        assert_eq!(
            problem(id, &[]).as_deref(),
            Some("A view's id is 1 to 40 lowercase letters, digits and dashes.")
        );
        let actions = Contributions {
            views: vec![view("a", vec!["x".into(); 51])],
            ..empty()
        };
        assert_eq!(
            problem(actions, &[]).as_deref(),
            Some("A view declares at most 50 actions, each 1 to 40 lowercase letters, digits and dashes.")
        );
        let twice = Contributions {
            views: vec![view("a", vec![]), view("a", vec![])],
            ..empty()
        };
        assert_eq!(
            problem(twice, &[]).as_deref(),
            Some("The view a is already registered.")
        );
    }

    #[test]
    fn a_music_plugin_has_no_view_that_opens_on_a_book() {
        for (slot, fine) in [
            (ViewSlot::Home, true),
            (ViewSlot::Settings, true),
            (ViewSlot::BookDetail, false),
            (ViewSlot::Reader, false),
        ] {
            let shown = View {
                slot,
                ..view("a", vec![])
            };
            let views = Contributions {
                views: vec![view("b", vec![]), shown],
                ..empty()
            };
            assert_eq!(apart_from_the_book(&views).is_ok(), fine, "{slot:?}");
        }
    }

    #[test]
    fn hooks_sources_and_schedules_have_their_reasons() {
        let none = Contributions {
            hooks: vec![hook("h", &[])],
            ..empty()
        };
        assert_eq!(problem(none, &[]).as_deref(), Some("A hook takes known events only."));
        let unknown = Contributions {
            hooks: vec![hook("h", &["book.burned"])],
            ..empty()
        };
        assert_eq!(
            problem(unknown, &[]).as_deref(),
            Some("A hook takes known events only.")
        );
        let finished = || Contributions {
            hooks: vec![hook("h", &["book.finished"])],
            ..empty()
        };
        assert_eq!(
            problem(finished(), &[]).as_deref(),
            Some("The owner has not granted 'events:book.finished'.")
        );
        assert_eq!(problem(finished(), &["events:book.finished"]), None);
        let twice = Contributions {
            hooks: vec![hook("h", &["book.finished"]), hook("h", &["book.finished"])],
            ..empty()
        };
        assert_eq!(
            problem(twice, &["events:book.finished"]).as_deref(),
            Some("The hook h is already registered.")
        );
        let source = Contributions {
            metadata_sources: vec![MetadataSource {
                id: "m".into(),
                label: "M".into(),
            }],
            ..empty()
        };
        assert_eq!(
            problem(source, &[]).as_deref(),
            Some("The owner has not granted 'library:read'.")
        );
        let fast = Contributions {
            schedules: vec![Schedule {
                name: "s".into(),
                every_seconds: 0,
            }],
            ..empty()
        };
        assert_eq!(
            problem(fast, &[]).as_deref(),
            Some("Scheduled tasks run at most once a second.")
        );
    }
}
