use std::future::Future;

use wordperch_notify_api::hooks::{Called, Hook, Hooks};
use wordperch_notify_api::targets::Event;

use crate::bindings::exports::wordperch::plugin::hooks::{
    EventBook, EventChapter, EventHighlight, EventQuiz, ReaderEvent,
};
use crate::host::Host;
use crate::imports::Caller;
use crate::running::{CALL_TIMEOUT, CallError};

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

pub fn chapter_name(event: &Event) -> Option<&str> {
    let opened = event.chapter.as_ref().and_then(|chapter| chapter.name.as_deref());
    let marked = || {
        event
            .highlight
            .as_ref()
            .and_then(|highlight| highlight.chapter_name.as_deref())
    };
    opened.or_else(marked)
}

impl Hooks for Host {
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
        let chapter = chapter_name(event).map(str::to_owned);
        let (hook, event) = (hook.to_owned(), reader_event(event));
        async move {
            let Some(running) = running else {
                return Called::Unavailable;
            };
            let told = running.deliver(&Caller::Plugin, &hook, &event, chapter.as_deref(), CALL_TIMEOUT);
            match told.await {
                Ok(Ok(())) => Called::Delivered,
                Ok(Err(failure)) => Called::Refused {
                    message: failure.message,
                    retry: failure.retry,
                    retry_after: failure.retry_after_seconds,
                },
                Err(CallError::Unavailable) => Called::Unavailable,
                Err(CallError::Timeout) => Called::TimedOut,
                Err(CallError::Failed(reason)) => {
                    tracing::warn!(target: "wordperch_plugins", plugin = running.id(), hook, reason, "a plugin's hook failed");
                    Called::Failed
                }
            }
        }
    }
}
