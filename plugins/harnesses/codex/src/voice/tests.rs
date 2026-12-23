use serde_json::{Value, json};

use wordperch_harness::{AnswerAudio, AnswerPiece, Conversation, Outcome, Output, Problem, Tools};

use super::Voice;

fn wrote(replies: &[Output]) -> Vec<Value> {
    replies
        .iter()
        .map(|reply| {
            let Output::Write(line) = reply else {
                panic!("{reply:?}")
            };
            assert_eq!(line.matches('\n').count(), 1, "one line each");
            serde_json::from_str(line).unwrap()
        })
        .collect()
}

fn method(replies: &[Output]) -> Vec<String> {
    wrote(replies)
        .iter()
        .map(|line| line["method"].as_str().unwrap().to_owned())
        .collect()
}

fn notice(name: &str, mut params: Value) -> String {
    params["threadId"] = json!("t1");
    json!({"method": format!("thread/realtime/{name}"), "params": params}).to_string()
}

fn sound(item: Option<&str>) -> String {
    notice(
        "outputAudio/delta",
        json!({"audio": {"data": "AQACAA==", "sampleRate": 24000, "numChannels": 1, "itemId": item}}),
    )
}

fn said(role: &str, text: &str) -> String {
    notice("transcript/done", json!({"role": role, "text": text}))
}

fn asked(offer: Option<&str>) -> Conversation {
    Conversation {
        instructions: "Prompt".into(),
        context: "Passage".into(),
        language: "en".into(),
        model: None,
        voice: None,
        offer: offer.map(str::to_owned),
        actions: Vec::new(),
        functions: Vec::new(),
        tools: Tools {
            server: "wordperch".into(),
            url: String::new(),
            token: String::new(),
            names: Vec::new(),
        },
        work: String::new(),
        earlier: Vec::new(),
    }
}

fn first() -> Voice {
    let (translator, replies) = Voice::open(asked(None));
    assert_eq!(method(&replies), ["initialize"]);
    translator
}

fn opened() -> Voice {
    let mut translator = first();
    let next = translator.line(r#"{"id":1,"result":{}}"#);
    assert_eq!(method(&next), ["initialized", "account/read"]);
    let next = translator.line(r#"{"id":2,"result":{"account":{"type":"chatgpt","planType":"plus"}}}"#);
    assert_eq!(method(&next), ["thread/start"]);
    let next = translator.line(r#"{"id":3,"result":{"thread":{"id":"t1"}}}"#);
    let start = &wrote(&next)[0];
    assert_eq!(start["method"], "thread/realtime/start");
    assert_eq!(start["params"]["prompt"], "Prompt");
    assert_eq!(start["params"]["initialItems"][0]["text"], "Passage");
    assert_eq!(translator.line(&notice("started", json!({}))), []);
    assert_eq!(translator.line(r#"{"id":4,"result":{}}"#), [Output::Started(None)]);
    translator
}

fn heard_audio(replies: &[Output]) -> Option<u32> {
    match replies {
        [] => None,
        [Output::Audio(AnswerAudio { answer, pcm })] => {
            assert_eq!(pcm, &[1, 0, 2, 0]);
            Some(*answer)
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_session_opens_and_carries_words_and_sound_both_ways() {
    let mut talk = opened();
    let sent = wrote(&talk.audio(&[1, 0, 2, 0]));
    assert_eq!(sent[0]["method"], "thread/realtime/appendAudio");
    assert_eq!(sent[0]["params"]["audio"]["data"], "AQACAA==");
    assert_eq!(sent[0]["params"]["audio"]["samplesPerChannel"], 2);
    assert_eq!(wrote(&talk.text("Who is Mara?"))[0]["params"]["text"], "Who is Mara?");
    assert_eq!(
        talk.line(&said("assistant", "She keeps the key.")),
        [Output::Answer(AnswerPiece {
            answer: 1,
            text: "She keeps the key.".into(),
            last: true
        })]
    );
    assert_eq!(
        heard_audio(&talk.line(&sound(Some("a")))),
        Some(1),
        "one answer, one number"
    );
    assert_eq!(talk.audio(&[1]), [], "half a sample");
    assert_eq!(talk.audio(&vec![0; 24_002]), [], "too much at once");
}

#[test]
fn late_sound_of_a_stopped_answer_is_dropped_after_the_next_question_too() {
    let mut talk = opened();
    talk.text("One?");
    assert_eq!(heard_audio(&talk.line(&sound(Some("a")))), Some(1));
    talk.interrupt();
    assert_eq!(talk.line(&sound(Some("a"))), []);
    assert_eq!(
        talk.line(&sound(Some("a2"))),
        [],
        "a further part of the stopped answer"
    );
    talk.text("Two?");
    assert_eq!(talk.line(&sound(Some("a2"))), []);
    assert_eq!(talk.line(&sound(Some("a"))), []);
    assert_eq!(heard_audio(&talk.line(&sound(Some("b")))), Some(2));
    assert_eq!(talk.line(&sound(Some("a2"))), []);
    assert_eq!(heard_audio(&talk.line(&sound(Some("b")))), Some(2));
}

#[test]
fn without_item_ids_a_stopped_answer_is_dropped_until_its_words_end() {
    let mut talk = opened();
    assert_eq!(heard_audio(&talk.line(&sound(None))), Some(1));
    talk.interrupt();
    assert_eq!(talk.line(&sound(None)), []);
    talk.audio(&[1, 0]);
    assert_eq!(talk.line(&sound(None)), [], "still the stopped answer");
    assert_eq!(talk.line(&said("assistant", "She keeps the key.")), []);
    assert_eq!(heard_audio(&talk.line(&sound(None))), Some(2));
}

#[test]
fn a_stopped_answer_that_had_said_everything_does_not_hold_up_the_next() {
    let mut talk = opened();
    talk.line(&said("assistant", "She keeps the key."));
    talk.interrupt();
    talk.text("Two?");
    assert_eq!(heard_audio(&talk.line(&sound(None))), Some(2));
}

#[test]
fn stopping_before_an_answer_arrives_drops_the_whole_answer() {
    let mut talk = opened();
    talk.text("One?");
    talk.interrupt();
    assert_eq!(talk.line(&sound(Some("a"))), []);
    assert_eq!(talk.line(&said("assistant", "Too late.")), []);
}

#[test]
fn refusals_become_wordperchs_categories_without_the_programs_words() {
    for (message, problem) in [
        ("401 Unauthorized for ada@example.org", Problem::SignedOut),
        ("You hit your usage limit", Problem::Account),
        ("boom 4012", Problem::Failed),
    ] {
        let mut talk = opened();
        let replies = talk.line(&notice("error", json!({"message": message})));
        let [Output::Ended(Outcome::Failed(failure))] = replies.as_slice() else {
            panic!("{replies:?}")
        };
        assert_eq!(failure.problem, problem, "{message}");
        assert!(!format!("{failure:?}").contains("ada@example.org"));
        assert_eq!(talk.line(&sound(None)), [], "nothing follows the end");
    }
}

#[test]
fn accounts_other_than_a_chatgpt_sign_in_are_refused() {
    for (account, problem) in [
        (json!(null), Problem::SignedOut),
        (json!({"type": "apiKey"}), Problem::Account),
    ] {
        let mut talk = first();
        talk.line(r#"{"id":1,"result":{}}"#);
        let replies = talk.line(&json!({"id": 2, "result": {"account": account}}).to_string());
        assert!(matches!(replies.as_slice(), [Output::Ended(Outcome::Failed(failure))] if failure.problem == problem));
    }
}

#[test]
fn ending_and_exiting_are_told_apart() {
    let mut talk = opened();
    assert_eq!(method(&talk.stop()), ["thread/realtime/stop"]);
    assert_eq!(talk.stop(), []);
    assert_eq!(
        talk.line(&notice("closed", json!({}))),
        [Output::Ended(Outcome::Finished(String::new()))]
    );
    assert_eq!(talk.exited(), []);
    let replies = opened().exited();
    assert_eq!(
        replies,
        [Output::Ended(Outcome::Failed(Problem::Unavailable.because("stopped")))]
    );
}

#[test]
fn noise_and_other_threads_are_ignored() {
    let mut talk = opened();
    for line in [
        "",
        "not json",
        "[]",
        r#"{"id":99,"result":{}}"#,
        r#"{"method":"thread/realtime/error","params":{"threadId":"t2","message":"boom"}}"#,
        r#"{"method":"thread/realtime/outputAudio/delta","params":{"threadId":"t1","audio":{"data":"AAA","sampleRate":48000,"numChannels":1}}}"#,
    ] {
        assert_eq!(talk.line(line), [], "{line}");
    }
}

#[test]
fn whatever_codex_asks_of_wordperch_is_declined() {
    let mut talk = opened();
    for asked in [
        "item/tool/call",
        "item/commandExecution/requestApproval",
        "mcpServer/elicitation/request",
    ] {
        let sent = wrote(&talk.line(&json!({"id": 5, "method": asked, "params": {}}).to_string()));
        assert_eq!(
            sent,
            [json!({"id": 5, "error": {"code": -32601, "message": "WordPerch doesn't do this."}})]
        );
    }
}

#[test]
fn a_webrtc_offer_waits_for_the_remote_sdp_answer() {
    let offer = "v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n";
    let answer = "v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n";
    let (mut talk, _) = Voice::open(asked(Some(offer)));
    talk.line(r#"{"id":1,"result":{}}"#);
    talk.line(r#"{"id":2,"result":{"account":{"type":"chatgpt"}}}"#);
    let started = wrote(&talk.line(r#"{"id":3,"result":{"thread":{"id":"t1"}}}"#));
    assert_eq!(
        started[0]["params"]["transport"],
        json!({"type": "webrtc", "sdp": offer})
    );
    assert_eq!(talk.line(r#"{"id":4,"result":{}}"#), []);
    assert_eq!(talk.line(&notice("started", json!({}))), []);
    assert_eq!(
        talk.line(&notice("sdp", json!({"sdp": answer}))),
        [Output::Started(Some(answer.into()))]
    );
}

#[test]
fn a_hand_off_never_runs_a_turn_whose_answer_nobody_hears() {
    let mut talk = opened();
    let turn = |thread: &str, id: &str| {
        json!({"method": "turn/started", "params": {"threadId": thread, "turn": {"id": id, "status": "inProgress"}}})
            .to_string()
    };
    for id in ["turn-1", "turn-2"] {
        let sent = wrote(&talk.line(&turn("t1", id)));
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["method"], "turn/interrupt");
        assert_eq!(sent[0]["params"], json!({"threadId": "t1", "turnId": id}));
        let already_over = json!({"id": sent[0]["id"], "error": {"code": -32600, "message": "no active turn"}});
        assert_eq!(talk.line(&already_over.to_string()), [], "the conversation goes on");
    }
    assert_eq!(talk.line(&turn("another", "turn-3")), []);
    assert_eq!(wrote(&talk.text("Who is Mara?")).len(), 1);
}
