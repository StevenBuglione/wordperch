use wordperch_plugin::manifest::Manifest;
use wordperch_plugin::{Contributions, HookFailure, Plugin, ReaderEvent, chapter_name, contribution_problems, storage};

#[derive(Default)]
struct HookRecorder;

const EVENTS: &[&str] = &["highlight.created", "book.finished"];

fn greedy() -> Contributions {
    Contributions::default().hook("greedy", "Take more", &["book.added"])
}

fn greedy_refused() -> Result<bool, String> {
    let manifest = Manifest::parse(include_str!("../plugin.json"))?;
    Ok(!contribution_problems(&manifest, &greedy()).is_empty())
}

fn failed(message: String) -> HookFailure {
    HookFailure {
        message,
        retry: false,
        retry_after_seconds: None,
    }
}

fn put(key: &str, value: &str) -> Result<(), HookFailure> {
    storage::put(key, value).map_err(|reason| failed(format!("storage: {reason}")))
}

impl Plugin for HookRecorder {
    fn start(&self) -> Result<Contributions, String> {
        let mut contributions = Contributions::default().hook("recorder", "Record events", EVENTS);
        let refused = greedy_refused()?;
        if !refused {
            contributions.hooks.extend(greedy().hooks);
        }
        storage::put("greedy-refused", &refused.to_string())?;
        Ok(contributions)
    }

    fn deliver(&self, hook: &str, event: ReaderEvent) -> Result<(), HookFailure> {
        match hook {
            "recorder" => {}
            "greedy" => return Ok(()),
            _ => {
                return Err(HookFailure {
                    message: format!("The plugin has no hook {hook}."),
                    retry: false,
                    retry_after_seconds: None,
                });
            }
        }
        let busy = event.highlight.as_ref().is_some_and(|h| h.quote.contains("busy"));
        let tried = format!("tried:{}", event.id);
        if busy && storage::get(&tried).is_none() {
            put(&tried, "1")?;
            return Err(HookFailure {
                message: "The recorder is busy.".into(),
                retry: true,
                retry_after_seconds: Some(5),
            });
        }
        let seen = format!("seen:{}", event.id);
        if storage::get(&seen).is_none() {
            put(&seen, &event.kind)?;
            if let Some(chapter) = chapter_name(&event) {
                put(&format!("chapter:{}", event.id), &chapter)?;
            }
            let count = storage::get("count").map_or(Ok(0), |c| c.parse::<i32>());
            let count = count.map_err(|e| failed(format!("count: {e}")))?;
            put("count", &(count + 1).to_string())?;
        }
        Ok(())
    }
}

wordperch_plugin::export!(HookRecorder, chapter_names);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::TestHost;
    use wordperch_plugin::{EventBook, EventHighlight, HookFailure, ReaderEvent};

    use super::HookRecorder;

    fn event(id: &str, kind: &str, quote: Option<&str>) -> ReaderEvent {
        ReaderEvent {
            id: id.into(),
            kind: kind.into(),
            at: 1_700_000_000,
            book: EventBook {
                id: "b1".into(),
                title: "A Synthetic Book".into(),
                authors: Vec::new(),
            },
            chapter: None,
            highlight: quote.map(|quote| EventHighlight {
                id: "h1".into(),
                quote: quote.into(),
                note: String::new(),
                href: "c1.xhtml".into(),
                chapter: Some(1),
            }),
            quiz: None,
            text_withheld: false,
        }
    }

    #[test]
    fn it_offers_only_its_granted_hook_and_records_the_refusal() {
        let host = TestHost::<HookRecorder>::new(include_str!("../plugin.json"));
        let hooks = host.start().unwrap().hooks;
        assert_eq!(hooks.len(), 1);
        assert_eq!(
            (hooks[0].id.as_str(), hooks[0].label.as_str()),
            ("recorder", "Record events")
        );
        assert_eq!(hooks[0].events, ["highlight.created", "book.finished"]);
        assert_eq!(host.storage()["greedy-refused"], "true");
    }

    #[test]
    fn it_records_each_event_once_and_retries_a_busy_highlight() {
        let host = TestHost::<HookRecorder>::new(include_str!("../plugin.json"));
        let busy = event("e1", "highlight.created", Some("I'm busy now"));
        assert_eq!(
            host.deliver("recorder", busy.clone()),
            Err(HookFailure {
                message: "The recorder is busy.".into(),
                retry: true,
                retry_after_seconds: Some(5)
            })
        );
        assert_eq!(host.deliver("recorder", busy.clone()), Ok(()));
        assert_eq!(host.deliver("recorder", busy), Ok(()));
        assert_eq!(host.deliver("recorder", event("e2", "book.finished", None)), Ok(()));
        let named = event("e3", "highlight.created", Some("A line"));
        assert_eq!(host.deliver_in("The Oiled Gate", "recorder", named), Ok(()));
        let storage = host.storage();
        assert_eq!(
            (
                storage["seen:e1"].as_str(),
                storage["seen:e2"].as_str(),
                storage["count"].as_str()
            ),
            ("highlight.created", "book.finished", "3")
        );
        assert_eq!(storage["chapter:e3"], "The Oiled Gate");
        assert!(!storage.contains_key("chapter:e1"), "nobody named a chapter");
        assert_eq!(storage["tried:e1"], "1");
    }
}
