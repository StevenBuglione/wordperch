use wordperch_signals::event::Spoken;
use wordperch_signals::{Label, Trace, development, send, turn};

use crate::tasks::model::{Part, Role};

pub(super) fn words(parts: &[Part]) -> String {
    let texts = parts.iter().filter_map(|part| {
        if let Part::Text { text } = part {
            Some(text.as_str())
        } else {
            None
        }
    });
    texts.collect::<Vec<_>>().join(" ")
}

pub(super) fn tell(reader: &str, task: &str, thread: &str, role: Role, words: &str) {
    let Some(development) = &development(reader) else {
        return;
    };
    let trace = turn::trace_of(task).unwrap_or_else(Trace::fresh);
    let who = Label::new(if role == Role::Reader { "reader" } else { "assistant" });
    trace.within(|| {
        send(Spoken {
            development,
            thread: Some(thread),
            who,
            text: words,
        });
    });
}
