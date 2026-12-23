mod exec;
mod models;
mod refusal;
mod voice;

#[cfg(test)]
mod service;
#[cfg(test)]
mod tests;

#[cfg(test)]
use wordperch_harness::checks;

use exec::Exec;
use voice::Voice;
use wordperch_harness::{Failure, Input, Operation, OperationKind, Output, Problem, Replies, Support, Translator};

const ACTIONS: [&str; 9] = [
    "pause", "continue", "back", "forward", "chapter", "return", "bookmark", "note", "undo",
];

#[derive(Debug)]
enum Codex {
    Exec(Box<Exec>),
    Voice(Box<Voice>),
}

impl Translator for Codex {
    fn support() -> Support {
        Support {
            revision: wordperch_harness::REVISION,
            operations: vec![OperationKind::Task, OperationKind::Conversation, OperationKind::Models],
            tasks: ["explain", "ask", "quiz", "recap", "xray", "word"]
                .map(Into::into)
                .into(),
            streaming: false,
            reasoning: false,
            chooses_model: true,
            images: false,
            actions: ACTIONS.map(str::to_owned).to_vec(),
        }
    }

    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure> {
        match operation {
            Operation::Task(task) => Ok(Self::Exec(Box::new(Exec::open(task, replies)))),
            Operation::Conversation(talk) => {
                let (voice, first) = Voice::open(talk.instructions, talk.context, talk.actions, talk.offer);
                for output in first {
                    replies.push(output);
                }
                Ok(Self::Voice(Box::new(voice)))
            }
            Operation::Models(cache) => {
                replies.push(Output::Models(models::listed(cache.as_deref().unwrap_or_default())));
                replies.finish("");
                Ok(Self::Exec(Box::default()))
            }
            Operation::Account => Err(Problem::Unsupported.because("has no account check")),
        }
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        let voice = match self {
            Self::Exec(exec) => return exec.handle(input, replies),
            Self::Voice(voice) => voice,
        };
        let outputs = match input {
            Input::Line(line) => voice.line(&line),
            Input::Audio(pcm) => voice.audio(&pcm),
            Input::Text(question) => voice.text(&question),
            Input::Interrupt => {
                voice.interrupt();
                Vec::new()
            }
            Input::Exited(_) => voice.exited(),
            Input::Stop => voice.stop(),
        };
        for output in outputs {
            replies.push(output);
        }
    }
}

wordperch_harness::translator!(Codex);
