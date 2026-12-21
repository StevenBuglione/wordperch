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

use bindings::exports::wordperch::plugin::harness::{
    AnswerAudio, Guest, Input, Operation, OperationKind, Outcome, Output, Support,
};

struct Lab;

impl Guest for Lab {
    fn describe() -> Support {
        Support {
            revision: 1,
            operations: vec![OperationKind::Conversation],
            tasks: Vec::new(),
            streaming: true,
            reasoning: false,
            chooses_model: false,
            images: false,
            tools: Vec::new(),
            actions: Vec::new(),
        }
    }

    fn open(_operation: Operation) -> Vec<Output> {
        vec![Output::Started(None)]
    }

    fn handle(input: Input) -> Vec<Output> {
        match input {
            Input::Text(wish) => misbehave(&wish),
            Input::Audio(pcm) => vec![Output::Audio(AnswerAudio { answer: 1, pcm })],
            Input::Stop => vec![Output::Ended(Outcome::Finished(String::new()))],
            Input::Line(_) | Input::Exited(_) | Input::Interrupt | Input::ToolResult(_) => Vec::new(),
        }
    }
}

#[expect(clippy::panic, reason = "a translator that traps is what this fixture is for")]
fn misbehave(wish: &str) -> Vec<Output> {
    match wish {
        "trap" => panic!("asked to trap"),
        "loop" => loop {
            std::hint::black_box(());
        },
        "grow" => {
            let mut kept: Vec<Vec<u8>> = Vec::new();
            loop {
                kept.push(std::hint::black_box(vec![1; 1 << 20]));
            }
        }
        "flood" => vec![Output::Write("x".repeat(6 << 20))],
        "after the end" => vec![
            Output::Ended(Outcome::Finished(String::new())),
            Output::Audio(AnswerAudio {
                answer: 2,
                pcm: vec![1, 0],
            }),
        ],
        _ => Vec::new(),
    }
}

bindings::export!(Lab);
