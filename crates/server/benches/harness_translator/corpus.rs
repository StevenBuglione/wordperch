use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use wordperch_plugins::harness::{Conversation, Input};

pub(crate) const THREAD: &str = "thread-voice";
const BYTES_PER_MILLISECOND: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Microphone,
    Answer,
    Words,
    Receipt,
    Control,
}

pub(crate) type Frame = Vec<(Part, Input)>;

pub(crate) fn request() -> Conversation {
    let passage = "Jory keeps the key to the lighthouse, and nobody else knows where it hangs. ".repeat(26);
    Conversation {
        instructions: "Answer from that passage only, briefly and in the reader's language.".into(),
        context: format!("The reader is reading The Lighthouse. The passage on their screen:\n\n{passage}"),
        language: "en".into(),
        model: None,
        actions: vec!["bookmark".into()],
    }
}

pub(crate) fn pcm(milliseconds: usize, seed: u32) -> Vec<u8> {
    let mut state = seed | 1;
    std::iter::repeat_with(|| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state.to_le_bytes()
    })
    .flatten()
    .take(milliseconds * BYTES_PER_MILLISECOND)
    .collect()
}

pub(crate) fn reply(id: u32, result: &Value) -> String {
    json!({"id": id, "result": result}).to_string()
}

pub(crate) fn notice(name: &str, mut params: Value) -> String {
    if let Some(params) = params.as_object_mut() {
        params.insert("threadId".into(), json!(THREAD));
    }
    json!({"method": format!("thread/realtime/{name}"), "params": params}).to_string()
}

pub(crate) fn sound(item: Option<&str>, pcm: &[u8]) -> String {
    let audio = json!({"data": STANDARD.encode(pcm), "sampleRate": 24_000, "numChannels": 1,
        "samplesPerChannel": pcm.len() / 2, "itemId": item});
    notice("outputAudio/delta", json!({"audio": audio}))
}

pub(crate) fn handshake() -> Vec<Input> {
    [
        reply(1, &json!({"userAgent": "stand-in"})),
        reply(2, &json!({"account": {"type": "chatgpt", "planType": "plus"}})),
        reply(3, &json!({"thread": {"id": THREAD}})),
        reply(4, &json!({})),
        notice("started", json!({"version": "v3"})),
    ]
    .into_iter()
    .map(Input::Line)
    .collect()
}

pub(crate) fn conversation(milliseconds: usize, seconds: usize) -> Vec<Frame> {
    let frames = seconds * 1_000 / milliseconds;
    let turn = (10_000 / milliseconds).max(2);
    let mut id = 4;
    let mut out = Vec::with_capacity(frames);
    for (number, seed) in (0..frames).zip(1..) {
        let mut frame = Vec::new();
        let (answer, place) = (number / turn, number % turn);
        if place == 0 && answer > 0 {
            interruption(&mut frame, &mut id, answer - 1, milliseconds);
        }
        id += 1;
        frame.push((Part::Microphone, Input::Audio(pcm(milliseconds, seed))));
        frame.push((Part::Receipt, Input::Line(reply(id, &json!({})))));
        let item = format!("item-{answer}");
        let line = sound(Some(&item), &pcm(milliseconds, seed + 7_919));
        frame.push((Part::Answer, Input::Line(line)));
        if number % 5 == 0 {
            let words = json!({"role": "assistant", "delta": "Jory keeps the key "});
            frame.push((Part::Words, Input::Line(notice("transcript/delta", words))));
        }
        if place == turn - 1 {
            let words = json!({"role": "assistant", "text": "Jory keeps the key to the lighthouse."});
            frame.push((Part::Words, Input::Line(notice("transcript/done", words))));
            let words = json!({"role": "user", "text": "Who keeps the key?"});
            frame.push((Part::Words, Input::Line(notice("transcript/done", words))));
            let item = json!({"item": {"type": "handoff_request", "input_transcript": "bookmark"}});
            frame.push((Part::Control, Input::Line(notice("itemAdded", item))));
        }
        out.push(frame);
    }
    out
}

fn interruption(frame: &mut Frame, id: &mut u32, stopped: usize, milliseconds: usize) {
    let item = format!("item-{stopped}");
    let late = || (Part::Answer, Input::Line(sound(Some(&item), &pcm(milliseconds, 3))));
    frame.push((Part::Control, Input::Interrupt));
    frame.push(late());
    *id += 1;
    frame.push((Part::Control, Input::Text("And who else knows?".into())));
    frame.push((Part::Receipt, Input::Line(reply(*id, &json!({})))));
    frame.push(late());
}
