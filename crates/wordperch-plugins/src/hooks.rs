//! The host behind readers' automations (slice 7c): [`Host`] implements `wordperch-notify`'s `Hooks` seam, so the
//! front door's delivery round reaches plugin hooks as Kotlin's `HookTarget` reaches them.
//!
//! A hook is called on the plugin's own instance ([`Caller::Plugin`]), as the WIT says of calls no reader makes, with
//! [`CALL_TIMEOUT`]: an event is something a reader did, not a request they are waiting on.

use std::future::Future;

use wordperch_notify::hooks::{Called, Hook, Hooks};
use wordperch_notify::targets::Event;

use crate::bindings::exports::wordperch::plugin::hooks::{
    EventBook, EventChapter, EventHighlight, EventQuiz, ReaderEvent,
};
use crate::host::Host;
use crate::imports::Caller;
use crate::running::{CALL_TIMEOUT, CallError};

/// The event as a hook receives it.
pub fn reader_event(event: &Event) -> ReaderEvent {
    ReaderEvent {
        id: event.id.clone(),
        kind: event.kind.clone(),
        at: event.at,
        book: EventBook {
            id: event.book.id.clone(),
            title: event.book.title.clone(),
            authors: event.book.authors.clone(),
        },
        chapter: event.chapter.as_ref().map(|chapter| EventChapter {
            href: chapter.href.clone(),
            number: chapter.number,
        }),
        highlight: event.highlight.as_ref().map(|highlight| EventHighlight {
            id: highlight.id.clone(),
            quote: highlight.quote.clone(),
            note: highlight.note.clone(),
            href: highlight.href.clone(),
            chapter: highlight.chapter,
        }),
        quiz: event.quiz.as_ref().map(|quiz| EventQuiz {
            correct: quiz.correct,
            total: quiz.total,
        }),
        text_withheld: event.text_withheld,
    }
}

impl Hooks for Host {
    /// The running plugins' hooks, in plugin id order and then the order each plugin listed them.
    fn hooks(&self) -> Vec<Hook> {
        self.running()
            .iter()
            .flat_map(|running| {
                running.contributions().hooks.iter().map(|hook| Hook {
                    plugin: running.id().to_owned(),
                    id: hook.id.clone(),
                    label: hook.label.clone(),
                    events: hook.events.clone(),
                })
            })
            .collect()
    }

    fn deliver(&self, plugin: &str, hook: &str, event: &Event) -> impl Future<Output = Called> + Send {
        let running = self.plugin(plugin);
        let (hook, event) = (hook.to_owned(), reader_event(event));
        async move {
            let Some(running) = running else {
                return Called::Unavailable;
            };
            match running.deliver(&Caller::Plugin, &hook, &event, CALL_TIMEOUT).await {
                Ok(Ok(())) => Called::Delivered,
                Ok(Err(failure)) => Called::Refused {
                    message: failure.message,
                    retry: failure.retry,
                    retry_after: failure.retry_after_seconds,
                },
                Err(CallError::Unavailable) => Called::Unavailable,
                Err(CallError::Timeout) => Called::TimedOut,
                Err(CallError::Failed(reason)) => {
                    tracing::warn!(target: "wordperch_plugins", "plugin {}: hook {hook} failed: {reason}", running.id());
                    Called::Failed
                }
            }
        }
    }
}
