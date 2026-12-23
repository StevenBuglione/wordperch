use wordperch_signals::event::{Spoken, Thought};
use wordperch_signals::{Label, send, turn};

use crate::tasks::model::{Part, Role};

#[derive(Debug, Default)]
pub(super) struct Words {
    text: String,
    thinking: String,
}

pub(super) fn words(parts: &[Part], thinks: bool) -> Words {
    let thoughts = parts.iter().filter_map(|part| {
        if let Part::Reasoning { text, .. } = part {
            Some(text.as_str())
        } else {
            None
        }
    });
    let texts = parts.iter().filter_map(|part| {
        if let Part::Text { text } = part {
            Some(text.as_str())
        } else {
            None
        }
    });
    Words {
        text: texts.collect::<Vec<_>>().join(" "),
        thinking: thoughts.filter(|_| thinks).collect::<Vec<_>>().join("\n\n"),
    }
}

pub(super) fn tell(reader: &str, task: &str, thread: &str, role: Role, words: &Words) {
    let Some((trace, development)) = &turn::telling(task, reader) else {
        return;
    };
    let who = Label::new(if role == Role::Reader { "reader" } else { "assistant" });
    trace.clone().within(|| {
        if !words.thinking.is_empty() {
            send(Thought {
                development,
                thread: Some(thread),
                text: &words.thinking,
            });
        }
        if !words.text.is_empty() {
            send(Spoken {
                development,
                thread: Some(thread),
                who,
                text: &words.text,
            });
        }
    });
}
