use serde_json::{Value, json};
use wordperch_harness::bench::Bench;
use wordperch_harness::{Conversation, HarnessSpec, Input, Operation, Output, Tools};

use crate::Codex;

pub(crate) fn spec() -> HarnessSpec {
    let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
    let spec: HarnessSpec = serde_json::from_value(manifest["harness"].clone()).unwrap();
    assert_eq!(spec.problems(), Vec::<String>::new());
    spec
}

#[test]
fn everything_live_voice_sends_is_in_the_manifest() {
    let talk = Conversation {
        instructions: "Answer from the passage.".into(),
        context: "Jory keeps the key.".into(),
        language: "en".into(),
        model: None,
        voice: None,
        offer: None,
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
    };
    let mut bench = Bench::<Codex>::open(&spec(), Operation::Conversation(talk));
    for (id, result) in [
        (1, json!({})),
        (2, json!({"account": {"type": "chatgpt"}})),
        (3, json!({"thread": {"id": "t1"}})),
        (4, json!({})),
    ] {
        bench.line(&json!({"id": id, "result": result}));
    }
    bench.line(&json!({"method": "thread/realtime/started", "params": {"threadId": "t1"}}));
    assert_eq!(bench.outputs, [Output::Started(None)]);
    bench.handle(Input::Audio(vec![1, 0]));
    bench.handle(Input::Text("Who keeps it?".into()));
    bench.handle(Input::Stop);
    assert_eq!(bench.refused, Vec::<String>::new());
    let last: Vec<&str> = bench.methods().into_iter().rev().take(3).collect();
    assert_eq!(
        last,
        [
            "thread/realtime/stop",
            "thread/realtime/appendText",
            "thread/realtime/appendAudio"
        ]
    );
    let webrtc = Conversation {
        instructions: "Answer from the passage.".into(),
        context: "Jory keeps the key.".into(),
        language: "en".into(),
        model: None,
        voice: None,
        offer: Some("v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n".into()),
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
    };
    let mut bench = Bench::<Codex>::open(&spec(), Operation::Conversation(webrtc));
    for (id, result) in [
        (1, json!({})),
        (2, json!({"account": {"type": "chatgpt"}})),
        (3, json!({"thread": {"id": "t1"}})),
        (4, json!({})),
    ] {
        bench.line(&json!({"id": id, "result": result}));
    }
    let answer = "v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n";
    bench.line(&json!({"method": "thread/realtime/sdp", "params": {"threadId": "t1", "sdp": answer}}));
    assert_eq!(bench.outputs, [Output::Started(Some(answer.into()))]);
    assert_eq!(bench.refused, Vec::<String>::new());
}

const OFF: [&str; 6] = [
    "shell_tool",
    "view_image",
    "apps",
    "plugins",
    "goals",
    "image_generation",
];

#[test]
fn the_command_line_offers_only_wordperchs_tools() {
    let values = wordperch_harness::Values {
        model: Some("gpt-first"),
        tools: Some(wordperch_harness::ToolServer {
            url: "http://10.88.0.2:8090/mcp",
            token: "wpt_one",
        }),
        ..wordperch_harness::Values::default()
    };
    let arguments = spec().task.unwrap().arguments(values).unwrap();
    assert_eq!(arguments.first().map(String::as_str), Some("exec"));
    assert_eq!(arguments.last().map(String::as_str), Some("-"));
    assert!(arguments.windows(2).any(|pair| pair == ["-m", "gpt-first"]));
    for unused in OFF {
        assert!(arguments.contains(&format!("features.{unused}=false")), "{unused}");
    }
    assert!(arguments.contains(&"mcp_servers.wordperch.url=\"http://10.88.0.2:8090/mcp\"".to_owned()));
    let talk = |voice| {
        let values = wordperch_harness::Values {
            voice,
            ..wordperch_harness::Values::default()
        };
        spec().conversation.unwrap().arguments(values).unwrap()
    };
    let own = talk(None);
    for unused in OFF {
        assert!(own.contains(&format!("features.{unused}=false")), "{unused} in a talk");
    }
    assert_eq!(own.last().map(String::as_str), Some("stdio://"));
    assert!(own.iter().all(|argument| !argument.contains("realtime.voice")));
    let voices = spec().voices;
    assert_eq!(voices.len(), 26);
    for voice in &voices {
        let wanted = format!("realtime.voice=\"{}\"", voice.id);
        assert!(
            talk(Some(&voice.id))
                .windows(2)
                .any(|pair| pair == ["-c", wanted.as_str()])
        );
    }
}

mod live_voice {
    use wordperch_harness::bench::Bench;
    use wordperch_harness::checks;
    use wordperch_harness::rehearsal::{Rehearsal, Rehearsed, now};
    use wordperch_harness::{Operation, Tools};

    fn agent() -> impl checks::Agent {
        Rehearsed {
            actions: Vec::new(),
            typed: true,
            opens: super::spec().opens,
            thinks: true,
            open: |mut operation| {
                if let Operation::Conversation(talk) = &mut operation {
                    talk.tools = Tools {
                        server: "wordperch".to_owned(),
                        names: vec!["get_chapter".to_owned()],
                        url: "http://10.88.0.2:8090/mcp".to_owned(),
                        token: "wpt_one".to_owned(),
                    };
                }
                let bench = Bench::<crate::Codex>::open(&super::spec(), operation);
                Rehearsal::new(bench, crate::service::AppServer::default())
            },
        }
    }

    wordperch_harness::voice_agent_checks!(std::future::ready(agent()), now);
}
