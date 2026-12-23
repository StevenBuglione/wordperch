use serde_json::Value;

use crate::{
    AgentWork, AnswerAudio, AnswerPiece, Failure, Input, Operation, Outcome, Output, Piece, Problem, Support, WorkState,
};

pub const REVISION: u32 = 2;

pub trait Translator: Sized + 'static {
    fn support() -> Support;
    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure>;
    fn handle(&mut self, input: Input, replies: &mut Replies);
}

impl Problem {
    pub fn because(self, detail: impl Into<String>) -> Failure {
        Failure {
            problem: self,
            detail: Some(detail.into()),
        }
    }
}

#[derive(Debug, Default)]
pub struct Replies {
    outputs: Vec<Output>,
    ended: bool,
}

impl Replies {
    pub fn push(&mut self, output: Output) {
        if !self.ended {
            self.ended = matches!(output, Output::Ended(_));
            self.outputs.push(output);
        }
    }

    pub fn send(&mut self, message: &Value) {
        self.push(Output::Write(format!("{message}\n")));
    }

    pub fn write(&mut self, text: impl Into<String>) {
        self.push(Output::Write(text.into()));
    }

    pub fn answer(&mut self, answer: u32, text: impl Into<String>, last: bool) {
        self.push(Output::Answer(AnswerPiece {
            answer,
            text: text.into(),
            last,
        }));
    }

    pub fn used_tool(&mut self, name: impl Into<String>) {
        self.push(Output::UsedTool(name.into()));
    }

    pub fn audio(&mut self, answer: u32, pcm: Vec<u8>) {
        self.push(Output::Audio(AnswerAudio { answer, pcm }));
    }

    pub fn reasoning(&mut self, text: impl Into<String>, last: bool) {
        self.push(Output::Reasoning(Piece {
            text: text.into(),
            last,
        }));
    }

    pub fn work(&mut self, id: impl Into<String>, state: WorkState) {
        self.push(Output::Work(AgentWork { id: id.into(), state }));
    }

    pub fn finish(&mut self, text: impl Into<String>) {
        self.push(Output::Ended(Outcome::Finished(text.into())));
    }

    pub fn fail(&mut self, failure: Failure) {
        self.push(Output::Ended(Outcome::Failed(failure)));
    }

    pub const fn ended(&self) -> bool {
        self.ended
    }

    pub fn into_outputs(self) -> Vec<Output> {
        self.outputs
    }
}

pub fn describe<T: Translator>() -> Support {
    Support {
        revision: REVISION,
        ..T::support()
    }
}

pub fn open<T: Translator>(session: &mut Option<T>, operation: Operation) -> Vec<Output> {
    let mut replies = Replies::default();
    match T::open(operation, &mut replies) {
        Ok(opened) if !replies.ended() => *session = Some(opened),
        Ok(_) => {}
        Err(failure) => replies.fail(failure),
    }
    replies.into_outputs()
}

pub fn handle<T: Translator>(session: &mut Option<T>, input: Input) -> Vec<Output> {
    let mut replies = Replies::default();
    if let Some(open) = session.as_mut() {
        open.handle(input, &mut replies);
    }
    if replies.ended() {
        *session = None;
    }
    replies.into_outputs()
}

pub fn checked<T: Translator>() {
    let operation = Operation::Account;
    let mut session = None;
    drop((
        describe::<T>(),
        open::<T>(&mut session, operation),
        handle(&mut session, Input::Stop),
    ));
}
