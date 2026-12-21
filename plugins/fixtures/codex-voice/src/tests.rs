use serde_json::{Value, json};

use super::translator::{Problem, Reply, Translator};

fn wrote(replies: &[Reply]) -> Vec<Value> {
    replies
        .iter()
        .map(|reply| {
            let Reply::Write(line) = reply else { panic!("{reply:?}") };
            assert_eq!(line.matches('\n').count(), 1, "one line each");
            serde_json::from_str(line).unwrap()
        })
        .collect()
}

fn method(replies: &[Reply]) -> Vec<String> {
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

fn first() -> Translator {
    let (translator, replies) = Translator::open("Prompt".into(), "Passage".into(), vec!["bookmark".into()]);
    assert_eq!(method(&replies), ["initialize"]);
    translator
}

fn opened() -> Translator {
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
    assert_eq!(translator.line(r#"{"id":4,"result":{}}"#), [Reply::Started]);
    translator
}

fn heard_audio(replies: &[Reply]) -> Option<u32> {
    match replies {
        [] => None,
        [Reply::Audio { answer, pcm }] => {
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
        [Reply::Answer {
            answer: 1,
            text: "She keeps the key.".into(),
            last: true
        }]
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
fn without_item_ids_sound_is_dropped_only_until_the_reader_asks_again() {
    let mut talk = opened();
    assert_eq!(heard_audio(&talk.line(&sound(None))), Some(1));
    talk.interrupt();
    assert_eq!(talk.line(&sound(None)), []);
    talk.audio(&[1, 0]);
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
fn an_action_is_proposed_once_by_exact_name_after_a_finished_turn() {
    let mut talk = opened();
    let ask = |text: &str| {
        notice(
            "itemAdded",
            json!({"item": {"type": "handoff_request", "input_transcript": text}}),
        )
    };
    assert_eq!(talk.line(&ask("bookmark")), [], "nobody has spoken");
    talk.line(&said("user", "Bookmark this."));
    assert_eq!(talk.line(&ask("delete everything")), []);
    assert_eq!(
        talk.line(&ask("bookmark")),
        [Reply::Proposed {
            action: "bookmark".into(),
            turn: 1
        }]
    );
    assert_eq!(talk.line(&ask("bookmark")), []);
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
        let [Reply::Failed(kind, detail)] = replies.as_slice() else {
            panic!("{replies:?}")
        };
        assert_eq!(*kind, problem, "{message}");
        assert!(!detail.contains("ada@example.org"));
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
        assert!(matches!(replies.as_slice(), [Reply::Failed(kind, _)] if *kind == problem));
    }
}

#[test]
fn ending_and_exiting_are_told_apart() {
    let mut talk = opened();
    assert_eq!(method(&talk.stop()), ["thread/realtime/stop"]);
    assert_eq!(talk.stop(), []);
    assert_eq!(talk.line(&notice("closed", json!({}))), [Reply::Finished]);
    assert_eq!(talk.exited(), []);
    let replies = opened().exited();
    assert_eq!(replies, [Reply::Failed(Problem::Unavailable, "App Server exited")]);
}

#[test]
fn noise_and_other_threads_are_ignored() {
    let mut talk = opened();
    for line in [
        "",
        "not json",
        "[]",
        r#"{"id":99,"result":{}}"#,
        r#"{"id":5,"method":"item/tool/call","params":{}}"#,
        r#"{"method":"thread/realtime/error","params":{"threadId":"t2","message":"boom"}}"#,
        r#"{"method":"thread/realtime/outputAudio/delta","params":{"threadId":"t1","audio":{"data":"AAA","sampleRate":48000,"numChannels":1}}}"#,
    ] {
        assert_eq!(talk.line(line), [], "{line}");
    }
}
