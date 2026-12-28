use std::sync::atomic::AtomicBool;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use wordperch_core::told::Told;
use wordperch_core::utf16;
use zeroize::Zeroizing;

use super::task::{TaskRequest, TaskResult};
use super::{
    AccountProvider, AccountStatus, BoxFuture, Capability, Declaration, Disconnection, Failure, Problem, SignIn,
};
use wordperch_providers_api::gate::Usage;

mod answer;
mod decimal;
mod endpoint;
mod fields;
mod sign_in;

pub use answer::{Answer, Limits, Prepared, Receipt};
pub use decimal::Decimal;
pub(crate) use fields::{Object, array, count, decimal, field_object, literal, object, present, text};
use sign_in::{KeySignIn, connection};

pub const KEYS_PAGE: &str = "https://openrouter.ai/settings/keys";
pub const REQUIRED_PARAMETERS: [&str; 2] = ["max_tokens", "structured_outputs"];
pub const TASKS: [&str; 6] = ["explain", "ask", "recap", "quiz", "xray", "word"];
const MAX_PASSAGES: usize = 16;
const MAX_PASSAGE_BYTES: usize = 24 * 1024;
const MAX_REPLY_BYTES: usize = 1 << 20;
const MAX_CATALOG_BYTES: usize = 16 << 20;

mod patterns {
    use super::LazyLock;
    use crate::pattern::Pattern;

    fn whole(pattern: &str) -> Pattern {
        Pattern::new(&format!("^(?:{pattern})$"))
    }

    pub(super) static KEY: LazyLock<Pattern> = LazyLock::new(|| whole("sk-or-v1-[0-9a-f]{64}"));
    pub(super) static GENERATION: LazyLock<Pattern> = LazyLock::new(|| whole("gen-[A-Za-z0-9_-]{1,128}"));
    pub(super) static LANGUAGE: LazyLock<Pattern> = LazyLock::new(|| whole("[a-z]{2,3}(-[A-Za-z0-9]{2,8})?"));
    pub(super) static MODEL: LazyLock<Pattern> =
        LazyLock::new(|| whole("[a-zA-Z0-9][a-zA-Z0-9_.-]*/[a-zA-Z0-9][a-zA-Z0-9_.-]*(:[a-z0-9]+)?"));
    pub(super) static TAG: LazyLock<Pattern> =
        LazyLock::new(|| whole("[a-z0-9][a-z0-9_-]*(/[a-z0-9][a-z0-9_-]*){0,2}"));
    pub(super) static NUMBER: LazyLock<Pattern> =
        LazyLock::new(|| whole("[0-9]{1,9}([.][0-9]{1,18})?([eE][-+]?[0-9]{1,2})?"));
}

pub fn generation_shaped(id: &str) -> bool {
    patterns::GENERATION.is_match(id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retention {
    ZeroData,
    FreeSample,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouterRoute {
    pub model: String,
    pub endpoint: String,
    pub ceiling_usd: Decimal,
    pub retention: Retention,
}

pub const ANY: &str = "*";

impl RouterRoute {
    pub fn new(model: &str, endpoint: &str, ceiling_usd: Decimal, retention: Retention) -> Result<Self, &'static str> {
        let lower = model.to_lowercase();
        if !patterns::MODEL.is_match(model) || lower.starts_with("openrouter/") || lower.ends_with("latest") {
            return Err("model");
        }
        if !patterns::TAG.is_match(endpoint) && endpoint != ANY {
            return Err("endpoint");
        }
        if ceiling_usd.signum() <= 0 || ceiling_usd > Decimal::from_int(1) {
            return Err("ceiling");
        }
        if retention == Retention::FreeSample && !model.ends_with(":free") {
            return Err("only a free variant may log prompts");
        }
        Ok(Self {
            model: model.to_owned(),
            endpoint: endpoint.to_owned(),
            ceiling_usd,
            retention,
        })
    }

    pub fn names(&self, slug: Option<&str>) -> bool {
        wordperch_intelligence_api::generation::names(&self.model, slug)
    }

    pub fn from_env(env: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let need = |name: &str| {
            env(name)
                .map(|v| utf16::trim(&v).to_owned())
                .filter(|v| !v.is_empty())
                .ok_or_else(|| format!("Set {name} for OpenRouter."))
        };
        let model = need("WORDPERCH_OPENROUTER_MODEL")?;
        let endpoint = need("WORDPERCH_OPENROUTER_ENDPOINT")?;
        let raw = need("WORDPERCH_OPENROUTER_CEILING_USD")?;
        let ceiling = Decimal::lenient(&raw)
            .filter(|c| c.signum() > 0 && *c <= Decimal::from_int(1))
            .ok_or_else(|| {
                format!(
                    "WORDPERCH_OPENROUTER_CEILING_USD is {raw}: it must be more than 0 and at most 1 US dollar, such as \
                     0.01. It is the most one request may cost."
                )
            })?;
        if endpoint == ANY {
            return Err("WORDPERCH_OPENROUTER_ENDPOINT must name one endpoint tag, such as meta.".into());
        }
        if !model.ends_with(":free") {
            return Err(format!(
                "WORDPERCH_OPENROUTER_MODEL is {model}: it must be a free model, such as meta/muse-ember-1.1:free."
            ));
        }
        Self::new(&model, &endpoint, ceiling, Retention::ZeroData).map_err(|why| match why {
            "model" => format!(
                "WORDPERCH_OPENROUTER_MODEL is {model}: it must name one OpenRouter model, such as meta/muse-ember-1.1:free."
            ),
            "endpoint" => {
                format!("WORDPERCH_OPENROUTER_ENDPOINT is {endpoint}: it must name one endpoint tag, such as meta.")
            }
            other => format!("OpenRouter's route can't run: {other}."),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reconciliation {
    pub reads: u32,
    pub pause: Duration,
}

impl Default for Reconciliation {
    fn default() -> Self {
        Self {
            reads: 13,
            pause: Duration::from_secs(15),
        }
    }
}

#[derive(Clone)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(Zeroizing::new(value.into()))
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(redacted)")
    }
}

pub trait ReaderKeys: Send + Sync {
    fn has(&self, reader: &str) -> Result<bool, String>;
    fn key(&self, reader: &str) -> Result<Option<Secret>, String>;
    fn link(&self, reader: &str, key: &str) -> Result<(), String>;
    fn refused(&self, reader: &str) -> Result<(), String>;
    fn remove(&self, reader: &str) -> Result<(), String>;
}

pub type AeadFn = Arc<dyn Fn() -> Option<Arc<wordperch_crypto::tink::Aead>> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub provider: String,
    pub prompt: Decimal,
    pub completion: Decimal,
    pub context_length: i64,
    pub reasons: bool,
    pub max_output: Option<i64>,
    pub free: bool,
    pub tag: String,
}

struct Reply {
    status: u16,
    json: Option<Object>,
}

struct Lost;

pub(super) enum Refusal {
    Key,
    Other(Failure),
}

impl From<Failure> for Refusal {
    fn from(failure: Failure) -> Self {
        Self::Other(failure)
    }
}

fn unavailable(detail: impl Into<String>) -> Failure {
    Failure::with(Problem::Unavailable, detail)
}

fn unknown(detail: impl Into<String>) -> Failure {
    Failure::with(Problem::OutcomeUnknown, detail)
}

#[derive(Clone)]
pub struct OpenRouter {
    keys: Arc<dyn ReaderKeys>,
    route: Arc<RouterRoute>,
    root: Arc<str>,
    host: Arc<str>,
    reconciliation: Reconciliation,
    free_only: bool,
    declaration: Arc<Declaration>,
}

impl std::fmt::Debug for OpenRouter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OpenRouter({}, {})", self.route.model, self.route.endpoint)
    }
}

pub fn declaration() -> Declaration {
    Declaration {
        id: "openrouter".into(),
        label: "OpenRouter".into(),
        recipient: "openrouter".into(),
        payer: wordperch_providers_api::PAID_BY_USE.into(),
        tasks: TASKS
            .iter()
            .map(|task| Capability {
                task,
                prose: *task == "ask",
            })
            .collect(),
        cost: Told::said(|language| {
            language.pick(
                "Each task spends your own OpenRouter credits. WordPerch checks the price and your key's remaining limit \
                 before sending, and refuses a key without a credit limit.",
                "Cada tarea gasta tus propios créditos de OpenRouter. WordPerch comprueba el precio y lo que le queda a tu \
                 clave antes de enviar, y rechaza una clave sin límite de crédito.",
            )
        }),
        data_handling: Told::said(|language| {
            language.pick(
                "The passages go to OpenRouter and the one endpoint WordPerch names, with data collection denied and \
                 zero data retention required. Your key stays in your vault on this server.",
                "Los pasajes van a OpenRouter y al único servicio que WordPerch indica, sin permitir que se recopilen \
                 datos y exigiendo que no se guarde nada. Tu clave se queda guardada y sellada en este servidor.",
            )
        }),
        monogram: Some("OR".into()),
        via: None,
    }
}

impl OpenRouter {
    pub fn new(keys: Arc<dyn ReaderKeys>, route: RouterRoute, base: &str, free_only: bool) -> Self {
        let root = base.trim_end_matches('/');
        let host = root
            .split_once("://")
            .map_or(root, |(_, rest)| rest)
            .split(['/', ':'])
            .next()
            .unwrap_or("")
            .to_owned();
        Self {
            keys,
            route: Arc::new(route),
            root: root.into(),
            host: host.into(),
            reconciliation: Reconciliation::default(),
            free_only,
            declaration: Arc::new(declaration()),
        }
    }

    #[must_use]
    pub fn reconciliation(mut self, reconciliation: Reconciliation) -> Self {
        self.reconciliation = reconciliation;
        self
    }

    pub fn route(&self) -> &RouterRoute {
        &self.route
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn free_only(&self) -> bool {
        self.free_only
    }

    async fn vault<T: Send + 'static>(
        &self,
        action: impl FnOnce(&dyn ReaderKeys) -> Result<T, String> + Send + 'static,
    ) -> Result<T, Failure> {
        let keys = Arc::clone(&self.keys);
        tokio::task::spawn_blocking(move || action(&*keys))
            .await
            .map_err(|_| unavailable("the reader's vault can't be opened (failed)"))?
            .map_err(|why| unavailable(format!("the reader's vault can't be opened ({why})")))
    }

    async fn key(&self, reader: &str) -> Result<Secret, Failure> {
        let reader = reader.to_owned();
        self.vault(move |keys| keys.key(&reader))
            .await?
            .ok_or_else(|| Failure::new(Problem::SignedOut))
    }

    async fn exchange(&self, path: &str, key: &Secret, limit: usize) -> Result<Reply, Lost> {
        let client = wordperch_net::client(Duration::from_secs(10), Duration::from_secs(30)).ok_or(Lost)?;
        let mut response = client
            .get(format!("{}/{path}", self.root))
            .header("Authorization", format!("Bearer {}", key.reveal()))
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|_| Lost)?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| Lost)? {
            body.extend_from_slice(&chunk);
            if body.len() > limit {
                return Ok(Reply { status, json: None });
            }
        }
        let json = std::str::from_utf8(&body).ok().and_then(object);
        Ok(Reply { status, json })
    }

    async fn read(&self, path: &str, key: &Secret, limit: usize) -> Result<Reply, Failure> {
        self.exchange(path, key, limit)
            .await
            .map_err(|Lost| unavailable("OpenRouter can't be reached"))
    }

    async fn refusing<T>(&self, reader: &str, result: Result<T, Refusal>) -> Result<T, Failure> {
        match result {
            Ok(value) => Ok(value),
            Err(Refusal::Other(failure)) => Err(failure),
            Err(Refusal::Key) => {
                let reader = reader.to_owned();
                self.vault(move |keys| keys.refused(&reader)).await?;
                Err(Failure::with(Problem::SignedOut, "OpenRouter refused the key"))
            }
        }
    }

    async fn key_record(&self, key: &Secret) -> Result<Object, Refusal> {
        let reply = self.read("key", key, MAX_REPLY_BYTES).await?;
        match reply.status {
            200 => {}
            401 | 403 => return Err(Refusal::Key),
            status => return Err(unavailable(format!("OpenRouter answered {status} for the key")).into()),
        }
        let data = reply
            .json
            .as_ref()
            .and_then(|j| field_object(j, "data"))
            .ok_or_else(|| unavailable("an unreadable key record"))?;
        if literal(&data, "is_management_key", "true") || literal(&data, "is_provisioning_key", "true") {
            return Err(Failure::with(Problem::Account, "a management key can't run tasks").into());
        }
        if present(&data, "organization_id") {
            return Err(Failure::with(Problem::Account, "an organization's key: the reader isn't the payer").into());
        }
        Ok(data)
    }

    async fn permitted(&self, key: &Secret) -> Result<(), Failure> {
        let reply = self.read("models/user", key, MAX_CATALOG_BYTES).await?;
        if reply.status != 200 {
            return Err(unavailable(format!(
                "the account's model filter is unavailable ({})",
                reply.status
            )));
        }
        let models = reply
            .json
            .as_ref()
            .and_then(|j| j.get("data"))
            .and_then(|d| array(d.get()))
            .ok_or_else(|| unavailable("an unreadable model filter"))?;
        let listed = models
            .iter()
            .filter_map(|m| object(m.get()))
            .any(|m| text(&m, "id").as_deref() == Some(self.route.model.as_str()));
        if listed {
            Ok(())
        } else {
            Err(Failure::with(
                Problem::Account,
                "the account's privacy settings exclude the route",
            ))
        }
    }
}

impl AccountProvider for OpenRouter {
    fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    fn status<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<AccountStatus, Failure>> {
        Box::pin(async move {
            connection(reader)?;
            let owner = reader.to_owned();
            let has = self.vault(move |keys| keys.has(&owner)).await?;
            Ok(if has {
                AccountStatus::Connected
            } else {
                AccountStatus::SignedOut
            })
        })
    }

    fn begin_sign_in<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Box<dyn SignIn>, Failure>> {
        Box::pin(async move {
            connection(reader)?;
            let sign_in: Box<dyn SignIn> = Box::new(KeySignIn {
                router: self.clone(),
                reader: reader.to_owned(),
                used: AtomicBool::new(false),
            });
            Ok(sign_in)
        })
    }

    fn disconnect<'a>(&'a self, reader: &'a str) -> BoxFuture<'a, Result<Disconnection, Failure>> {
        Box::pin(async move {
            connection(reader)?;
            let owner = reader.to_owned();
            let had = self
                .vault(move |keys| {
                    let had = keys.has(&owner)?;
                    keys.remove(&owner)?;
                    Ok(had)
                })
                .await?;
            Ok(if had {
                Disconnection::Removed
            } else {
                Disconnection::Absent
            })
        })
    }

    fn run(&self, _request: TaskRequest) -> BoxFuture<'_, Result<TaskResult, Failure>> {
        Box::pin(async { Err(unavailable("OpenRouter runs readers' tasks only in the AI sandbox")) })
    }

    fn usage<'a>(&'a self, reader: &'a str, reference: &'a str) -> BoxFuture<'a, Result<Option<Usage>, Failure>> {
        Box::pin(self.recorded(reader, reference))
    }
}

pub fn catalogue(url: String) -> wordperch_providers_api::catalog::Fetch {
    let url: Arc<str> = url.into();
    Box::new(move || {
        let url = Arc::clone(&url);
        Box::pin(async move {
            let client = wordperch_net::client(Duration::from_secs(10), Duration::from_secs(20))?;
            let response = client
                .get(&*url)
                .header("Accept", "application/json")
                .send()
                .await
                .ok()?;
            let status = response.status().as_u16();
            let body = response.text().await.ok()?;
            (status == 200 && utf16::utf16_len(&body) < 8_000_000).then_some(body)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::sign_in::describe;
    use super::*;

    fn d(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    #[test]
    fn decimals_hold_prices_exactly() {
        assert_eq!(d("0.000150"), d("1.5E-4"));
        assert!(d("0.0000002") < d("0.000001"));
        assert_eq!(d("0.0000002").shifted(6).plain(), "0.2");
        assert_eq!(d("0").shifted(6).plain(), "0");
        assert_eq!(d("12").shifted(6).plain(), "12000000");
        assert_eq!(d("0.0000001").millionths(), Some(1));
        assert_eq!(d("0.000002").millionths(), Some(2));
        assert_eq!(d("12.0").count(), Some(12));
        assert_eq!(d("1.5").count(), None);
        assert_eq!(Decimal::parse("-1"), None);
        assert_eq!(Decimal::parse("1234567890"), None);
        let sum = d("0.000001")
            .times(Decimal::from_int(600))
            .unwrap()
            .plus(d("0.5"))
            .unwrap();
        assert_eq!(sum.plain(), "0.5006");
        assert!(d("1e-99") > Decimal::ZERO && d("1e-99") < d("1e-98"));
    }

    #[test]
    fn routes_refuse_what_breaks_their_rules() {
        let one = Decimal::from_int(1);
        assert!(RouterRoute::new("meta/muse:free", "meta", one, Retention::FreeSample).is_ok());
        assert_eq!(
            RouterRoute::new("openrouter/auto", "meta", one, Retention::ZeroData),
            Err("model")
        );
        assert_eq!(
            RouterRoute::new("meta/muse-latest", "meta", one, Retention::ZeroData),
            Err("model")
        );
        assert_eq!(
            RouterRoute::new("meta/muse", "Meta", one, Retention::ZeroData),
            Err("endpoint")
        );
        assert_eq!(
            RouterRoute::new("meta/muse", "*", d("1.01"), Retention::ZeroData),
            Err("ceiling")
        );
        assert_eq!(
            RouterRoute::new("meta/muse", "*", one, Retention::FreeSample),
            Err("only a free variant may log prompts")
        );
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| (*v).to_owned())
        };
        let read = |pairs| RouterRoute::from_env(&env(pairs));
        assert_eq!(read(&[]).unwrap_err(), "Set WORDPERCH_OPENROUTER_MODEL for OpenRouter.");
        let ok = read(&[
            ("WORDPERCH_OPENROUTER_MODEL", "meta/muse:free"),
            ("WORDPERCH_OPENROUTER_ENDPOINT", "meta"),
            ("WORDPERCH_OPENROUTER_CEILING_USD", " 0.01 "),
        ])
        .unwrap();
        assert_eq!(ok.ceiling_usd, d("0.01"));
        let paid = read(&[
            ("WORDPERCH_OPENROUTER_MODEL", "meta/muse"),
            ("WORDPERCH_OPENROUTER_ENDPOINT", "meta"),
            ("WORDPERCH_OPENROUTER_CEILING_USD", "2"),
        ]);
        assert!(paid.unwrap_err().starts_with("WORDPERCH_OPENROUTER_CEILING_USD is 2: "));
    }

    #[test]
    fn a_pasted_key_is_described_by_its_shape_only() {
        assert_eq!(describe("abc\ndef"), "the key spans 2 lines");
        assert_eq!(describe("sk-abc"), "an OpenRouter key starts with sk-or-");
        assert_eq!(describe("sk-or-v1-12"), "the key has 11 characters");
    }
}
