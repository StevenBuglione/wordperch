mod refusal;
#[cfg(test)]
mod tests;
mod translator;

#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
mod bindings {
    wit_bindgen::generate!({
        world: "harness-plugin",
        path: "../../wit",
        default_bindings_module: "crate::bindings",
    });
}

use std::cell::RefCell;

use bindings::exports::wordperch::plugin::harness::{
    AnswerAudio, AnswerPiece, Failure, Guest, HeardPiece, Input, Operation, OperationKind, Outcome, Output, Problem,
    ProposedAction, Support,
};
use translator::{Reply, Translator};

thread_local! {
    static SESSION: RefCell<Option<Translator>> = const { RefCell::new(None) };
}

struct Component;

impl Guest for Component {
    fn describe() -> Support {
        Support {
            revision: 1,
            operations: vec![OperationKind::Conversation],
            tasks: Vec::new(),
            streaming: true,
            reasoning: false,
            chooses_model: false,
            images: false,
            tools: false,
            actions: vec!["bookmark".into()],
        }
    }

    fn open(operation: Operation) -> Vec<Output> {
        let Operation::Conversation(talk) = operation else {
            return vec![Output::Ended(Outcome::Failed(Failure {
                problem: Problem::Unsupported,
                detail: None,
            }))];
        };
        let (session, replies) = Translator::open(talk.instructions, talk.context, talk.actions);
        SESSION.with_borrow_mut(|slot| *slot = Some(session));
        outputs(replies)
    }

    fn handle(input: Input) -> Vec<Output> {
        SESSION.with_borrow_mut(|slot| {
            let Some(session) = slot else { return Vec::new() };
            outputs(match input {
                Input::Line(line) => session.line(&line),
                Input::Audio(pcm) => session.audio(&pcm),
                Input::Text(question) => session.text(&question),
                Input::Interrupt => {
                    session.interrupt();
                    Vec::new()
                }
                Input::Exited(_) => session.exited(),
                Input::Stop => session.stop(),
                Input::ToolResult(_) => Vec::new(),
            })
        })
    }
}

fn outputs(replies: Vec<Reply>) -> Vec<Output> {
    replies.into_iter().map(output).collect()
}

fn output(reply: Reply) -> Output {
    match reply {
        Reply::Write(text) => Output::Write(text),
        Reply::Started => Output::Started(None),
        Reply::Heard { turn, text, last } => Output::Heard(HeardPiece { turn, text, last }),
        Reply::Answer { answer, text, last } => Output::Answer(AnswerPiece { answer, text, last }),
        Reply::Audio { answer, pcm } => Output::Audio(AnswerAudio { answer, pcm }),
        Reply::Proposed { action, turn } => Output::Proposed(ProposedAction { action, turn }),
        Reply::Finished => Output::Ended(Outcome::Finished(String::new())),
        Reply::Failed(problem, detail) => Output::Ended(Outcome::Failed(Failure {
            problem: match problem {
                translator::Problem::SignedOut => Problem::SignedOut,
                translator::Problem::Account => Problem::Account,
                translator::Problem::Unavailable => Problem::Unavailable,
                translator::Problem::Failed => Problem::Failed,
            },
            detail: Some(detail.into()),
        })),
    }
}

#[expect(unsafe_code, reason = "wit-bindgen generates this code")]
mod component {
    use super::{Component, bindings};

    bindings::export!(Component);
}
