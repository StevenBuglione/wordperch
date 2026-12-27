use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use wordperch_core::utf16;
use wordperch_providers_api::task::{Citation, StudyItem, check};

use super::{
    AccountModel, AccountStatus, Accounts, BoxFuture, Branding, Declaration, Destination, Disclosure, Disconnection,
    Draft, Execution, Failure, ModelDiscovery, ModelInfo, ModelSource, Outcome, Problem, Provider, SignIn,
    TaskCapability, TaskRequest, TaskResult, Usage,
};

pub const GOOD_CODE: &str = "fake-code-123";
pub const REFUSED_CODE: &str = "fake-code-456";
pub const PASSAGE: &str = "Mara left the old iron key with Jory beside the river. Then she walked home.";
pub const MODEL: &str = "fake-1";
pub const HOST: &str = "provider.example";
pub const LOCAL_HOST: &str = "127.0.0.1";

pub fn models() -> Vec<ModelInfo> {
    vec![
        ModelInfo::new(MODEL, "Fake one"),
        ModelInfo {
            tasks: vec!["explain".into(), "word".into()],
            ..ModelInfo::new("fake-mini", "Fake mini")
        },
    ]
}

pub fn declaration() -> Declaration {
    Declaration {
        id: "fake".into(),
        label: "Fake provider".into(),
        execution: Execution::InProcess,
        destination: Destination::Remote,
        recipient: "example".into(),
        payer: "none".into(),
        account: AccountModel::ReaderSignIn,
        tasks: ["explain", "ask", "xray", "word", "recap", "quiz"]
            .into_iter()
            .map(TaskCapability::text)
            .collect(),
        disclosure: Disclosure {
            cost: "Free. A stand-in for tests.".into(),
            data_handling: "Keeps nothing. A stand-in for tests.".into(),
            licensing: "Part of WordPerch's tests.".into(),
            sign_in: Some("A stand-in sign-in with one accepted code.".into()),
        },
        recipe: None,
        device_sign_in: None,
        hosts: vec![HOST.into()],
        branding: Some(Branding {
            monogram: "FK".into(),
            site: Some(HOST.into()),
            via: None,
        }),
        models: Some(ModelDiscovery {
            source: ModelSource::Declared,
            models: models(),
        }),
        actions: Vec::new(),
    }
}

#[derive(Debug, Default)]
struct Readers {
    signed_in: BTreeSet<String>,
    revoked: BTreeSet<String>,
}

#[derive(Debug)]
pub struct FakeProvider {
    declaration: Declaration,
    code: String,
    readers: Mutex<Readers>,
    stall: AtomicBool,
    unground: AtomicBool,
    interrupt: AtomicBool,
    pub limited: AtomicBool,
    ran: Mutex<Vec<String>>,
}

impl Default for FakeProvider {
    fn default() -> Self {
        Self::new(declaration())
    }
}

impl FakeProvider {
    pub fn new(declaration: Declaration) -> Self {
        Self {
            declaration,
            code: GOOD_CODE.into(),
            readers: Mutex::default(),
            stall: AtomicBool::new(false),
            unground: AtomicBool::new(false),
            interrupt: AtomicBool::new(false),
            limited: AtomicBool::new(false),
            ran: Mutex::default(),
        }
    }

    pub fn stall_next_run(&self) {
        self.stall.store(true, Ordering::SeqCst);
    }

    pub fn stalled(&self) -> bool {
        !self.stall.load(Ordering::SeqCst)
    }

    pub fn unground_next_answer(&self) {
        self.unground.store(true, Ordering::SeqCst);
    }

    pub fn interrupt_next_answer(&self) {
        self.interrupt.store(true, Ordering::SeqCst);
    }

    pub fn revoke(&self, reader: &str) {
        self.readers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .revoked
            .insert(reader.into());
    }

    pub fn ran(&self) -> Vec<String> {
        self.ran.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn per_reader(&self) -> bool {
        self.declaration.account.per_reader()
    }

    fn admit(&self, request: &TaskRequest) -> Result<ModelInfo, Failure> {
        if self.declaration.task(&request.task).is_none() {
            return Err(Failure::new(Problem::Unsupported));
        }
        let wanted = request.model.as_deref().unwrap_or(MODEL);
        let model = models()
            .into_iter()
            .find(|m| m.id == wanted)
            .ok_or_else(|| Failure::with(Problem::Unsupported, "another model"))?;
        if !model.tasks.is_empty() && !model.tasks.contains(&request.task) {
            return Err(Failure::with(Problem::Unsupported, "not on this model"));
        }
        if self.per_reader() {
            let mut readers = self.readers.lock().unwrap_or_else(PoisonError::into_inner);
            if readers.revoked.remove(&request.reader) {
                readers.signed_in.remove(&request.reader);
            }
            if !readers.signed_in.contains(&request.reader) {
                return Err(Failure::new(Problem::SignedOut));
            }
        }
        if self.limited.load(Ordering::SeqCst) {
            return Err(Failure::with(Problem::Unavailable, "the model can't write this format"));
        }
        Ok(model)
    }

    async fn answer(&self, request: TaskRequest) -> Result<Outcome, Failure> {
        let model = self.admit(&request)?;
        if self.stall.swap(false, Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        let reference = {
            let mut ran = self.ran.lock().unwrap_or_else(PoisonError::into_inner);
            ran.push(request.reader.clone());
            format!("fake-{}", ran.len())
        };
        (request.on_reference)(&reference);
        if self.interrupt.swap(false, Ordering::SeqCst) {
            return Err(Failure::with(Problem::OutcomeUnknown, "the reply was lost"));
        }
        let usage = Usage {
            model: Some(model.id),
            reference: Some(reference),
            ..Usage::default()
        };
        let host = if self.declaration.destination == Destination::Local {
            LOCAL_HOST
        } else {
            HOST
        };
        let draft = self.draft(&request)?;
        Ok(Outcome {
            result: TaskResult { draft, usage },
            destinations: vec![host.into()],
        })
    }

    fn draft(&self, request: &TaskRequest) -> Result<Draft, Failure> {
        let passage = request.passages.first().map_or("", String::as_str);
        let evidence = if self.unground.swap(false, Ordering::SeqCst) {
            "words that are not there".to_owned()
        } else {
            let sentence = passage.split('.').next().unwrap_or_default();
            utf16::trim(&utf16::take(sentence, 80)).to_owned()
        };
        let cited = vec![Citation {
            passage: 0,
            label: "Where it happens".into(),
        }];
        let plain = format!("In plain words: {evidence}.");
        if let Some(study) = &request.study {
            let prompt = if study.mode == "quiz" {
                "What happens first?"
            } else {
                ""
            };
            let item = StudyItem {
                passage: 0,
                kind: "Recap".into(),
                point: plain,
                prompt: prompt.into(),
                quote: evidence,
            };
            return Ok(Draft::StudySet(vec![item]));
        }
        match request.task.as_str() {
            "explain" => check(
                request,
                Draft::Explanation {
                    meaning: plain,
                    evidence,
                },
            ),
            "ask" if request.question.is_some() => Ok(Draft::Answer {
                title: evidence,
                subtitle: String::new(),
                facts: Vec::new(),
                because: plain,
                citations: cited,
                follow_ups: Vec::new(),
                form: None,
            }),
            "xray" if request.subject.is_some() => Ok(Draft::Entity {
                name: request.subject.clone().unwrap_or_default(),
                role: String::new(),
                description: format!("Named in: {evidence}."),
                facts: Vec::new(),
                citations: cited,
            }),
            "word" if request.word.is_some() => Ok(Draft::Definition {
                part_of_speech: "word".into(),
                definition: format!(
                    "The word {} as the sentence uses it.",
                    request.word.as_deref().unwrap_or("")
                ),
                translation: String::new(),
                sentence: String::new(),
            }),
            _ => Err(Failure::new(Problem::Unsupported)),
        }
    }
}

struct FakeSignIn {
    reader: String,
    code: String,
    used: AtomicBool,
    connect: Box<dyn Fn(&str) + Send + Sync>,
}

impl SignIn for FakeSignIn {
    fn authorize_url(&self) -> &'static str {
        "https://provider.example/authorize"
    }

    fn domain(&self) -> &'static str {
        HOST
    }

    fn prepare(&self, pasted: &str) -> Result<String, Failure> {
        let trimmed = utf16::trim(pasted);
        let length = utf16::utf16_len(trimmed);
        if !(8..=256).contains(&length) || trimmed.chars().any(|c| !('\u{21}'..='\u{7e}').contains(&c)) {
            return Err(Failure::with(
                Problem::SignInCodeFormat,
                format!("The code has {length} characters"),
            ));
        }
        Ok(trimmed.to_owned())
    }

    fn submit(&self, code: String) -> BoxFuture<'_, Result<AccountStatus, Failure>> {
        Box::pin(async move {
            if self.used.swap(true, Ordering::SeqCst) || code != self.code {
                return Err(Failure::with(Problem::SignInFailed, "The provider refused the code"));
            }
            (self.connect)(&self.reader);
            Ok(AccountStatus::Connected)
        })
    }

    fn cancel(&self) {
        self.used.store(true, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone)]
pub struct Fake(std::sync::Arc<FakeProvider>);

impl Fake {
    pub fn new(provider: FakeProvider) -> Self {
        Self(std::sync::Arc::new(provider))
    }

    pub fn get(&self) -> &FakeProvider {
        &self.0
    }
}

impl Accounts for Fake {
    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        let connected = self
            .0
            .readers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .signed_in
            .contains(reader);
        Box::pin(async move {
            Ok(if connected {
                AccountStatus::Connected
            } else {
                AccountStatus::SignedOut
            })
        })
    }

    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        let provider = std::sync::Arc::clone(&self.0);
        let sign_in = FakeSignIn {
            reader: reader.to_owned(),
            code: self.0.code.clone(),
            used: AtomicBool::new(false),
            connect: Box::new(move |reader| {
                provider
                    .readers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .signed_in
                    .insert(reader.to_owned());
            }),
        };
        let sign_in: Box<dyn SignIn> = Box::new(sign_in);
        Box::pin(async move { Ok(sign_in) })
    }

    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        let mut readers = self.0.readers.lock().unwrap_or_else(PoisonError::into_inner);
        let had = readers.signed_in.remove(reader);
        readers.revoked.remove(reader);
        let left = if had {
            Disconnection::Removed
        } else {
            Disconnection::Absent
        };
        Box::pin(async move { Ok(left) })
    }
}

impl Provider for Fake {
    fn declaration(&self) -> &Declaration {
        &self.0.declaration
    }

    fn accounts(&self) -> Option<&dyn Accounts> {
        let accounts: &dyn Accounts = self;
        self.0.per_reader().then_some(accounts)
    }

    fn run(&self, request: TaskRequest) -> BoxFuture<'_, Result<Outcome, Failure>> {
        Box::pin(self.0.answer(request))
    }

    fn models<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Vec<ModelInfo>, Failure>> {
        let discovery = self.0.declaration.models.clone();
        let signed_in = self
            .0
            .readers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .signed_in
            .contains(reader);
        Box::pin(async move {
            let Some(discovery) = discovery else {
                return Ok(Vec::new());
            };
            match discovery.source {
                ModelSource::Account if !signed_in => Err(Failure::new(Problem::SignedOut)),
                ModelSource::Account => Ok(models()),
                ModelSource::Default | ModelSource::Declared | ModelSource::Configured => Ok(discovery.models),
            }
        })
    }
}
