use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

use serde_json::{Value, json};
use wordperch_intelligence::providers::accounts::Entry;
use wordperch_intelligence::providers::readers::ReaderProviders;
use wordperch_intelligence_api::gate::Usage;
use wordperch_intelligence_api::providers::task::{Citation, Draft, TaskRequest, TaskResult};
use wordperch_intelligence_api::providers::turns::Turns as _;
use wordperch_intelligence_api::providers::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Failure, Problem, SignIn,
};

use super::super::super::super::Api;
use super::super::super::super::ai_turns::Desk;
use crate::Tested;

#[derive(Debug, Clone)]
pub(in crate::api) enum Step {
    Call(&'static str, Value),
    Say(Vec<&'static str>),
    Think(&'static str),
}

pub(in crate::api) fn say(pieces: &[&'static str]) -> Step {
    Step::Say(pieces.to_vec())
}

pub(in crate::api) fn keep(text: &str) -> Step {
    Step::Call("remember", json!({"text": text, "kind": "view"}))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::api) struct Asked {
    pub(in crate::api) known: Option<String>,
    pub(in crate::api) earlier: Vec<String>,
    pub(in crate::api) names: Vec<String>,
    pub(in crate::api) whole: String,
}

fn whole(request: &TaskRequest) -> String {
    let texts = [
        &request.locator,
        &request.question,
        &request.about,
        &request.known,
        &request.book,
        &request.subject,
        &request.word,
    ];
    format!(
        "{texts:?} {:?} {:?} {:?}",
        request.passages, request.earlier, request.study
    )
}

#[derive(Debug, Default)]
pub(in crate::api) struct Script {
    pub(in crate::api) steps: Mutex<VecDeque<Step>>,
    pub(in crate::api) asked: Mutex<Vec<Asked>>,
    pub(in crate::api) told: Mutex<Vec<Value>>,
}

struct Scripted {
    declaration: Declaration,
    script: Arc<Script>,
    api: Weak<Api<Tested>>,
}

impl Scripted {
    async fn call(&self, token: &str, tool: &str, arguments: &Value) -> Value {
        let message = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}});
        let answered = Desk(Weak::clone(&self.api)).answer(format!("Bearer {token}"), message.to_string());
        let (status, body) = answered.await;
        assert_eq!(status, 200, "{body}");
        let body: Value = serde_json::from_str(&body).unwrap();
        body["result"]["structuredContent"].clone()
    }

    async fn step(&self, token: &str, request: &TaskRequest, step: Step) -> String {
        match step {
            Step::Say(pieces) => said(request, &pieces),
            Step::Think(thought) => {
                (request.on_reasoning)(thought, false);
                String::new()
            }
            Step::Call(tool, arguments) => {
                let told = self.call(token, tool, &arguments).await;
                self.script.told.lock().unwrap().push(told);
                String::new()
            }
        }
    }
}

impl AccountProvider for Scripted {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    fn status<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(async { Ok(AccountStatus::Connected) })
    }

    fn begin_sign_in<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        Box::pin(async { Err(Failure::new(Problem::Unsupported)) })
    }

    fn disconnect<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(async { Ok(Disconnection::Removed) })
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(async move {
            let opened = Desk(Weak::clone(&self.api)).open(request.turn(), Arc::clone(&request.on_tool));
            self.script.asked.lock().unwrap().push(Asked {
                known: request.known.clone(),
                earlier: request.earlier.iter().map(|turn| turn.text.clone()).collect(),
                names: opened.names.clone(),
                whole: whole(&request),
            });
            let mut text = String::new();
            let steps: Vec<Step> = self.script.steps.lock().unwrap().drain(..).collect();
            for step in steps {
                text.push_str(&self.step(&opened.token, &request, step).await);
            }
            if text.is_empty() {
                text.push_str(&said(&request, &["As you like."]));
            }
            Ok(TaskResult {
                draft: draft(&request, text),
                usage: Usage::default(),
            })
        })
    }
}

fn said(request: &TaskRequest, pieces: &[&str]) -> String {
    for piece in pieces {
        (request.on_text)(piece);
    }
    pieces.concat()
}

fn draft(request: &TaskRequest, text: String) -> Draft {
    if request.prose {
        return Draft::Prose {
            text,
            reasoning: String::new(),
        };
    }
    Draft::Answer {
        title: "Mara".into(),
        subtitle: String::new(),
        facts: vec![text],
        because: String::new(),
        citations: vec![Citation {
            passage: 0,
            label: "Mara walked past".into(),
        }],
        follow_ups: Vec::new(),
        form: None,
    }
}

pub(in crate::api) fn entry(id: &'static str, prose: bool, script: &Arc<Script>, api: Weak<Api<Tested>>) -> Entry {
    let capability = |task| Capability { task, prose };
    let provider = Scripted {
        declaration: Declaration {
            id: id.into(),
            label: id.into(),
            recipient: "this test".into(),
            payer: "local".into(),
            tasks: vec![capability("ask"), capability("explain")],
            cost: "Nothing".into(),
            data_handling: "Nothing leaves".into(),
            monogram: None,
            via: None,
        },
        script: Arc::clone(script),
        api,
    };
    Entry {
        id: id.into(),
        label: id.into(),
        domain: "example.test".into(),
        connections: Arc::new(ReaderProviders::new(Arc::new(provider))),
        method: "api_key",
        slot: None,
        not_for: Arc::new(|_| None),
        harness: None,
        cost: None,
        data_handling: None,
    }
}
