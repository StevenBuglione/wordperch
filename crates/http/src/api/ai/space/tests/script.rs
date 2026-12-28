use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, Weak};

use serde_json::{Value, json};
use tokio::sync::Notify;
use wordperch_intelligence_api::gate::Usage;
use wordperch_intelligence_api::tasks::model::ToolState;
use wordperch_providers::accounts::Entry;
use wordperch_providers::formats::RouterFormat;
use wordperch_providers::readers::ReaderProviders;
use wordperch_providers_api::task::{Citation, Draft, TaskRequest, TaskResult};
use wordperch_providers_api::turns::{ToolFn, Turns as _, Used};
use wordperch_providers_api::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Failure, PAID_BY_USE, Problem,
    SignIn,
};

use super::super::super::super::Api;
use super::super::super::super::ai_accounts::may_use_ai;
use super::super::super::super::ai_turns::Desk;
use crate::Tested;

#[derive(Debug, Clone)]
pub(in crate::api) enum Step {
    Call(&'static str, Value),
    Say(Vec<&'static str>),
    Think(Vec<&'static str>),
    Private(&'static str),
    OwnNotes,
    TakenBack,
    OnlyPlans,
    Held(&'static str, Value),
    Fill(Value),
    Hang,
    Nothing,
}

pub(in crate::api) fn say(pieces: &[&'static str]) -> Step {
    Step::Say(pieces.to_vec())
}

pub(in crate::api) fn think(pieces: &[&'static str]) -> Step {
    Step::Think(pieces.to_vec())
}

pub(in crate::api) fn keep(text: &str) -> Step {
    Step::Call("remember", json!({"text": text, "kind": "view"}))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::api) struct Asked {
    pub(in crate::api) known: Option<String>,
    pub(in crate::api) notes: Option<String>,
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
        &request.notes,
        &request.book,
        &request.subject,
        &request.word,
    ];
    format!(
        "{texts:?} {:?} {:?} {:?} {:?}",
        request.passages, request.earlier, request.study, request.written
    )
}

#[derive(Debug, Default)]
pub(in crate::api) struct Script {
    pub(in crate::api) steps: Mutex<VecDeque<Step>>,
    pub(in crate::api) asked: Mutex<Vec<Asked>>,
    pub(in crate::api) readied: Mutex<Vec<String>>,
    pub(in crate::api) told: Mutex<Vec<Value>>,
    pub(in crate::api) token: Mutex<String>,
    pub(in crate::api) reached: Notify,
    pub(in crate::api) hold: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
    pub(in crate::api) release: Mutex<Option<std::sync::mpsc::Sender<()>>>,
    pub(in crate::api) standing: Mutex<HashMap<String, Standing>>,
    pub(in crate::api) turned_off: Mutex<HashSet<&'static str>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::api) enum Standing {
    SignedOut,
    Starting,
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

    fn listener(&self, request: &TaskRequest) -> ToolFn {
        let (used, script) = (Arc::clone(&request.on_tool), Arc::clone(&self.script));
        Arc::new(move |told: Used| {
            let running = told.call.state == ToolState::Running;
            used(told);
            let held = script.hold.lock().unwrap().take_if(|_| running);
            if let Some(held) = held {
                script.reached.notify_one();
                let _released = held.recv();
            }
        })
    }

    async fn step(&self, token: &str, request: &TaskRequest, step: Step) -> String {
        match step {
            Step::Nothing => String::new(),
            Step::Fill(form) => form.to_string(),
            Step::OwnNotes => {
                let off = r#"INSERT INTO ai_preference VALUES(?,1,'{"keepNotes":false}')"#;
                let store = self.api.upgrade().unwrap().store().unwrap();
                let reader = request.reader.clone();
                store
                    .write(|tx| tx.execute(off, [&reader]).map_err(wordperch_store::Error::from))
                    .unwrap();
                String::new()
            }
            Step::Private(book) => {
                let hide = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)";
                let store = self.api.upgrade().unwrap().store().unwrap();
                let (reader, book) = (request.reader.clone(), book.to_owned());
                store
                    .write(|tx| tx.execute(hide, [&reader, &book]).map_err(wordperch_store::Error::from))
                    .unwrap();
                String::new()
            }
            step @ (Step::TakenBack | Step::OnlyPlans) => {
                let store = self.api.upgrade().unwrap().store().unwrap();
                let left = i64::from(matches!(step, Step::OnlyPlans)) * 2;
                store
                    .write(|tx| {
                        tx.execute("UPDATE display_device SET own_ai=?", [left])
                            .map_err(wordperch_store::Error::from)
                    })
                    .unwrap();
                String::new()
            }
            Step::Hang => {
                self.script.reached.notify_one();
                std::future::pending().await
            }
            Step::Held(tool, arguments) => {
                let (release, held) = std::sync::mpsc::channel();
                *self.script.hold.lock().unwrap() = Some(held);
                *self.script.release.lock().unwrap() = Some(release);
                let message = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": tool, "arguments": arguments}});
                let answering = Desk(Weak::clone(&self.api)).answer(format!("Bearer {token}"), message.to_string());
                drop(tokio::spawn(answering).await);
                String::new()
            }
            Step::Say(pieces) => said(request, &pieces),
            Step::Think(pieces) => {
                for piece in pieces {
                    (request.on_reasoning)(piece, true);
                }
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

struct Closing(Desk<Tested>, String);

impl Drop for Closing {
    fn drop(&mut self) {
        self.0.close(&self.1);
    }
}

impl AccountProvider for Scripted {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    fn status<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        let standing = self
            .script
            .standing
            .lock()
            .unwrap()
            .get(self.declaration.id.as_ref())
            .copied();
        Box::pin(async move {
            match standing {
                Some(Standing::SignedOut) => Ok(AccountStatus::SignedOut),
                Some(Standing::Starting) => Err(Failure::new(Problem::Unavailable)),
                None => Ok(AccountStatus::Connected),
            }
        })
    }

    fn begin_sign_in<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        Box::pin(async { Err(Failure::new(Problem::Unsupported)) })
    }

    fn disconnect<'a>(&'a self, _reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(async { Ok(Disconnection::Removed) })
    }

    fn stand_by(&self, reader: &str) {
        let readied = format!("{} for {reader}", self.declaration.id);
        self.script.readied.lock().unwrap().push(readied);
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(async move {
            let desk = Desk(Weak::clone(&self.api));
            let opened = desk.open(request.turn(), self.listener(&request));
            let _closing = Closing(desk, opened.token.clone());
            self.script.token.lock().unwrap().clone_from(&opened.token);
            self.script.asked.lock().unwrap().push(Asked {
                known: request.known.clone(),
                notes: request.notes.clone(),
                earlier: request.earlier.iter().map(|turn| turn.text.clone()).collect(),
                names: opened.names.clone(),
                whole: whole(&request),
            });
            let mut text = String::new();
            let steps: Vec<Step> = self.script.steps.lock().unwrap().drain(..).collect();
            let silent = steps.iter().any(|step| matches!(step, Step::Nothing));
            for step in steps {
                text.push_str(&self.step(&opened.token, &request, step).await);
            }
            if text.is_empty() && !silent {
                text.push_str(&said(&request, &["As you like."]));
            }
            let draft = match RouterFormat::of(&request).filter(|_| request.written.is_some()) {
                Some(form) => form.draft(&text, "").ok_or_else(|| Failure::new(Problem::Failed))?,
                None => draft(&request, text),
            };
            Ok(TaskResult {
                draft,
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

fn entity(told: &Value) -> Draft {
    let said = |name: &str| told[name].as_str().unwrap_or_default().to_owned();
    let citations = told["citations"].as_array().into_iter().flatten();
    Draft::Entity {
        name: said("name"),
        role: said("role"),
        description: said("description"),
        facts: serde_json::from_value(told["facts"].clone()).unwrap_or_default(),
        citations: citations
            .map(|one| Citation {
                passage: one["passage"].as_i64().unwrap(),
                label: one["label"].as_str().unwrap().to_owned(),
            })
            .collect(),
    }
}

fn draft(request: &TaskRequest, text: String) -> Draft {
    if request.prose {
        return Draft::Prose {
            text,
            reasoning: String::new(),
        };
    }
    if request.task == "xray" {
        return entity(&serde_json::from_str(&text).unwrap());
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
    let permitted = may_use_ai(&api);
    let provider = Scripted {
        declaration: Declaration {
            id: id.into(),
            label: id.into(),
            recipient: "this test".into(),
            payer: if id == "paid" { PAID_BY_USE } else { "local" }.into(),
            tasks: ["ask", "explain", "recap", "quiz", "xray"].map(capability).to_vec(),
            cost: "Nothing".into(),
            data_handling: "Nothing leaves".into(),
            monogram: None,
            via: None,
        },
        script: Arc::clone(script),
        api,
    };
    let switches = Arc::clone(script);
    let offered = Arc::new(move || !switches.turned_off.lock().unwrap().contains(id));
    Entry {
        id: id.into(),
        label: id.into(),
        domain: "example.test".into(),
        connections: Arc::new(
            ReaderProviders::new(Arc::new(provider))
                .while_offered(offered)
                .while_permitted(permitted),
        ),
        method: "api_key",
        slot: None,
        not_for: Arc::new(|_| None),
        harness: None,
        cost: None,
        data_handling: None,
    }
}
