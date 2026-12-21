use anyhow::{Result, ensure};
use wordperch_plugins::harness::{Input, Operation, Outcome, Output, Session, Translator as Wasm};

use crate::corpus;
use crate::translator::{Reply, Translator};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Native,
    Wasm,
}

pub(crate) enum Talker {
    Native(Box<Translator>),
    Wasm(Box<Session>),
}

#[derive(Debug)]
pub(crate) enum Said {
    Native(Vec<Reply>),
    Wasm(Vec<Output>),
}

impl Said {
    pub(crate) const fn len(&self) -> usize {
        match self {
            Self::Native(replies) => replies.len(),
            Self::Wasm(outputs) => outputs.len(),
        }
    }

    pub(crate) fn canonical(&self) -> Vec<String> {
        match self {
            Self::Native(replies) => replies.iter().map(native).collect(),
            Self::Wasm(outputs) => outputs.iter().map(wasm).collect(),
        }
    }
}

impl Talker {
    pub(crate) async fn open(kind: Kind, translator: &Wasm) -> Result<Self> {
        let request = corpus::request();
        Ok(match kind {
            Kind::Native => {
                let (translator, first) = Translator::open(request.instructions, request.context, request.actions);
                std::hint::black_box(first);
                Self::Native(Box::new(translator))
            }
            Kind::Wasm => {
                let (session, first) = translator.open(&Operation::Conversation(request)).await?;
                std::hint::black_box(first);
                Self::Wasm(Box::new(session))
            }
        })
    }

    pub(crate) async fn started(kind: Kind, translator: &Wasm) -> Result<Self> {
        let mut talker = Self::open(kind, translator).await?;
        let mut last = 0;
        for input in corpus::handshake() {
            last = talker.handle(&input).await?.len();
        }
        ensure!(last == 1, "the conversation did not start");
        Ok(talker)
    }

    pub(crate) async fn handle(&mut self, input: &Input) -> Result<Said> {
        Ok(match self {
            Self::Native(translator) => Said::Native(match input {
                Input::Line(line) => translator.line(line),
                Input::Audio(pcm) => translator.audio(pcm),
                Input::Text(question) => translator.text(question),
                Input::Interrupt => {
                    translator.interrupt();
                    Vec::new()
                }
                Input::Exited(_) => translator.exited(),
                Input::Stop => translator.stop(),
                Input::ToolResult(_) => Vec::new(),
            }),
            Self::Wasm(session) => Said::Wasm(session.handle(input).await?),
        })
    }
}

fn native(reply: &Reply) -> String {
    match reply {
        Reply::Write(line) => format!("write {line}"),
        Reply::Started => "started".into(),
        Reply::Heard { turn, text, last } => format!("heard {turn} {last} {text}"),
        Reply::Answer { answer, text, last } => format!("answer {answer} {last} {text}"),
        Reply::Audio { answer, pcm } => format!("audio {answer} {pcm:?}"),
        Reply::Proposed { action, turn } => format!("proposed {turn} {action}"),
        Reply::Finished => "finished".into(),
        Reply::Failed(_, detail) => format!("failed {detail}"),
    }
}

fn wasm(output: &Output) -> String {
    match output {
        Output::Write(line) => format!("write {line}"),
        Output::Started(_) => "started".into(),
        Output::Heard(piece) => format!("heard {} {} {}", piece.turn, piece.last, piece.text),
        Output::Answer(piece) => format!("answer {} {} {}", piece.answer, piece.last, piece.text),
        Output::Audio(audio) => format!("audio {} {:?}", audio.answer, audio.pcm),
        Output::Proposed(proposal) => format!("proposed {} {}", proposal.turn, proposal.action),
        Output::Ended(Outcome::Finished(_)) => "finished".into(),
        Output::Ended(Outcome::Failed(failure)) => format!("failed {}", failure.detail.as_deref().unwrap_or_default()),
        Output::CloseInput
        | Output::Reference(_)
        | Output::Reasoning(_)
        | Output::ToolCall(_)
        | Output::Usage(_)
        | Output::Account(_)
        | Output::Models(_) => format!("unexpected {output:?}"),
    }
}
