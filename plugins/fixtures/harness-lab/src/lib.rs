use wordperch_harness::bindings::exports::wordperch::plugin::harness::Guest;
use wordperch_harness::{Input, Operation, OperationKind, Output, Problem, Replies, Support};

#[derive(Debug)]
struct Lab;

impl Guest for Lab {
    fn describe() -> Support {
        Support {
            revision: wordperch_harness::REVISION,
            operations: vec![OperationKind::Conversation],
            tasks: Vec::new(),
            streaming: true,
            reasoning: false,
            chooses_model: false,
            images: false,
            tools: false,
            actions: Vec::new(),
        }
    }

    fn open(operation: Operation) -> Vec<Output> {
        let mut replies = Replies::default();
        if matches!(operation, Operation::Conversation(_)) {
            replies.push(Output::Started(None));
        } else {
            replies.fail(Problem::Unsupported.because("only talks"));
        }
        replies.into_outputs()
    }

    fn handle(input: Input) -> Vec<Output> {
        let mut replies = Replies::default();
        match input {
            Input::Text(wish) if wish == "after the end" => {
                replies.finish("");
                let mut outputs = replies.into_outputs();
                outputs.push(Output::CloseInput);
                return outputs;
            }
            Input::Text(wish) => misbehave(&wish, &mut replies),
            Input::Audio(pcm) => replies.audio(1, pcm),
            Input::Stop => replies.finish(""),
            Input::Exited(_) => replies.fail(Problem::Failed.because("ended")),
            Input::Line(_) | Input::Interrupt | Input::ToolResult(_) => {}
        }
        replies.into_outputs()
    }
}

#[expect(clippy::panic, reason = "a translator that traps is what this fixture is for")]
fn misbehave(wish: &str, replies: &mut Replies) {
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
        "flood" => replies.write("x".repeat(6 << 20)),
        "write" => replies.write("{\"method\":\"terminal/create\"}\n"),
        _ => {}
    }
}

#[cfg(target_arch = "wasm32")]
wordperch_harness::bindings::export_world!(Lab with_types_in wordperch_harness::bindings);

#[cfg(not(target_arch = "wasm32"))]
const _: fn(Input) -> Vec<Output> = <Lab as Guest>::handle;
