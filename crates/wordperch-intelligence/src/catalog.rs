//! The chat's model menu (Kotlin `AiModelCatalog`, #211, #241): each of the reader's AI accounts with its models,
//! a default per answered mode, the reader's starred models and the ones they used lately; and OpenRouter's public
//! model list (`OpenRouterModels`), fetched at most every six hours.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use serde_json::Value;
use wordperch_domain::kotlin;

use crate::preferences::Preferences;
use crate::tasks::model::ModelChoice;
use crate::tasks::wire::{Mode, Obj, Wire};
use crate::threads::{ACCOUNT_PREFIX, ANSWERED};

/// Why a paid model can't be picked while Free models only is on (`PAID_OFF`).
pub const PAID_OFF: &str = "Turn off Free models only in Settings to use paid models";

/// `ModelOption`: one model choice Settings offers the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelOption {
    pub id: String,
    pub label: String,
    pub service: String,
    pub destination: String,
    pub tasks: Vec<String>,
    pub status: String,
    pub billing: String,
}

/// `AiModel`: one model of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the model's features, as Kotlin lists them"
)]
pub struct Model {
    pub id: String,
    pub label: String,
    pub hint: Option<String>,
    pub description: Option<String>,
    pub context: Option<i32>,
    pub reasoning: bool,
    pub tools: bool,
    pub vision: bool,
    pub free: bool,
    pub price: Option<String>,
    pub section: Option<String>,
}

impl Model {
    fn named(id: &str, label: &str, free: bool, section: Option<&str>) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            hint: None,
            description: None,
            context: None,
            reasoning: false,
            tools: false,
            vision: false,
            free,
            price: None,
            section: section.map(str::to_owned),
        }
    }
}

impl Wire for Model {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("label", self.label.as_str())
            .opt("hint", self.hint.as_deref())
            .opt("description", self.description.as_deref())
            .opt("context", self.context)
            .def("reasoning", self.reasoning, !self.reasoning)
            .def("tools", self.tools, !self.tools)
            .def("vision", self.vision, !self.vision)
            .def("free", self.free, !self.free)
            .opt("price", self.price.as_deref())
            .opt("section", self.section.as_deref())
            .done()
    }
}

/// `AiModelAccount`: one of the reader's accounts in the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelAccount {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub monogram: String,
    pub account: Option<String>,
    pub cost_line: String,
    pub privacy_line: String,
    pub free: bool,
    pub models: Vec<Model>,
}

impl Wire for ModelAccount {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode)
            .put("id", self.id.as_str())
            .put("provider", self.provider.as_str())
            .put("label", self.label.as_str())
            .put("monogram", self.monogram.as_str())
            .opt("account", self.account.as_deref())
            .put("costLine", self.cost_line.as_str())
            .put("privacyLine", self.privacy_line.as_str())
            .def("free", self.free, !self.free)
            .list("models", &self.models, mode)
            .done()
    }
}

/// `AiModels`: the menu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Models {
    pub accounts: Vec<ModelAccount>,
    /// By mode, in `ANSWERED`'s order.
    pub defaults: Vec<(String, ModelChoice)>,
    pub favorites: Vec<ModelChoice>,
    pub recent: Vec<ModelChoice>,
}

impl Wire for Models {
    fn wire(&self, mode: Mode) -> Value {
        let defaults: serde_json::Map<String, Value> =
            self.defaults.iter().map(|(m, c)| (m.clone(), c.wire(mode))).collect();
        Obj::new(mode)
            .list("accounts", &self.accounts, mode)
            .def("defaults", Value::Object(defaults), self.defaults.is_empty())
            .list("favorites", &self.favorites, mode)
            .list("recent", &self.recent, mode)
            .done()
    }
}

/// `AiModelFavorites`: the reader's starred models, as `PUT …/models/favorites` takes and answers them.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Favorites {
    #[serde(default)]
    pub favorites: Vec<ModelChoice>,
}

impl Wire for Favorites {
    fn wire(&self, mode: Mode) -> Value {
        Obj::new(mode).list("favorites", &self.favorites, mode).done()
    }
}

/// `AiTaskProviders.destination`: who a provider sends to, in the reader's words.
pub fn destination(recipient: &str) -> String {
    match recipient.to_lowercase().as_str() {
        "anthropic" => "Anthropic".into(),
        "openai" => "OpenAI".into(),
        "openrouter" => "OpenRouter".into(),
        "local" => "your server".into(),
        _ => capitalized(recipient),
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// `AiTaskProviders.account`: whose allowance a charge draws on.
pub fn account_of(charge: &str) -> &'static str {
    match charge {
        "allowance" => "your plan",
        "none" => "your account",
        _ => "your key",
    }
}

fn hint(status: &str) -> Option<String> {
    match status {
        "ready" => None,
        "needs_sign_in" => Some("Sign in again in Settings".into()),
        _ => Some("Not reachable now".into()),
    }
}

fn monogram(service: &str) -> String {
    kotlin::take(service, 1).to_uppercase()
}

/// `account`: an account with the one model Settings chose for it.
pub fn account(option: &ModelOption) -> ModelAccount {
    let free = option.label.ends_with(":free");
    let provider = option.destination.to_lowercase();
    let service = &option.service;
    let cost_line = if free || option.billing == "none" {
        "No cost"
    } else if option.billing == "allowance" {
        "Uses your plan's limits"
    } else {
        "Uses your key's credits"
    };
    let privacy_line = if free {
        "Free models may keep what's sent".to_owned()
    } else {
        format!("Sent to {} under your account's settings", destination(&provider))
    };
    let model = Model {
        hint: hint(&option.status),
        ..Model::named(
            &option.label,
            option.label.strip_suffix(":free").unwrap_or(&option.label),
            free,
            free.then_some("free"),
        )
    };
    ModelAccount {
        id: option.id.clone(),
        provider,
        label: if free {
            format!("Free · {service}")
        } else {
            service.clone()
        },
        monogram: monogram(service),
        account: (!free).then(|| account_of(&option.billing).to_owned()),
        cost_line: cost_line.to_owned(),
        privacy_line,
        free,
        models: vec![model],
    }
}

/// `openRouterAccount`: a reader's OpenRouter key, with OpenRouter's whole list (`listed`) and their own model first.
pub fn open_router_account(option: &ModelOption, settings: &Preferences, listed: &[Model]) -> ModelAccount {
    let free_only = settings.open_router_free_only;
    let own = settings
        .open_router_free_model
        .clone()
        .filter(|m| m.ends_with(":free"))
        .unwrap_or_else(|| option.label.clone());
    let current = if free_only {
        own.clone()
    } else {
        own.strip_suffix(":free").unwrap_or(&own).to_owned()
    };
    let unavailable = hint(&option.status);
    let first = listed.iter().find(|m| m.id == current).cloned().unwrap_or_else(|| {
        let free = current.ends_with(":free");
        let after = current.split_once('/').map_or(current.as_str(), |(_, rest)| rest);
        Model::named(
            &current,
            after.strip_suffix(":free").unwrap_or(after),
            free,
            Some(if free { "free" } else { "paid" }),
        )
    });
    let models = std::iter::once(first)
        .chain(listed.iter().filter(|m| m.id != current).cloned())
        .map(|m| {
            let why = unavailable
                .clone()
                .or_else(|| (free_only && !m.free).then(|| PAID_OFF.to_owned()));
            Model { hint: why, ..m }
        })
        .collect();
    ModelAccount {
        id: option.id.clone(),
        provider: "openrouter".into(),
        label: option.service.clone(),
        monogram: monogram(&option.service),
        account: (!free_only).then(|| account_of(&option.billing).to_owned()),
        cost_line: if free_only {
            "Free models only: no cost"
        } else {
            "Paid models use your key's credits"
        }
        .into(),
        privacy_line: if free_only {
            "Free models may keep what's sent"
        } else {
            "Paid models keep nothing; free ones may keep what's sent"
        }
        .into(),
        free: free_only,
        models,
    }
}

/// What the menu is made from (`IntelligenceState` and the routes' extras).
#[derive(Debug, Clone, Default)]
pub struct Inputs<'a> {
    /// The reader's choices, as Settings lists them.
    pub options: &'a [ModelOption],
    pub settings: Option<&'a Preferences>,
    /// The model Settings' automatic choice would run, if any.
    pub automatic: Option<&'a str>,
    /// The latest choice per mode ([`crate::threads::chosen`]).
    pub chosen: &'a [(String, ModelChoice)],
    pub recent: &'a [ModelChoice],
    /// Accounts whose models come from OpenRouter's list.
    pub choosers: &'a [String],
    /// Other accounts' own model lists.
    pub listed: Option<&'a HashMap<String, Vec<Model>>>,
    /// OpenRouter's list, when a chooser needs it.
    pub open_router: &'a [Model],
}

/// `AiModelCatalog.of`.
pub fn of(inputs: &Inputs<'_>) -> Models {
    let default_settings = Preferences::default();
    let settings = inputs.settings.unwrap_or(&default_settings);
    let accounts: Vec<ModelAccount> = inputs
        .options
        .iter()
        .filter(|o| o.id.starts_with(ACCOUNT_PREFIX))
        .map(|o| {
            let listed = inputs.listed.and_then(|l| l.get(&o.id)).filter(|l| !l.is_empty());
            if inputs.choosers.contains(&o.id) {
                open_router_account(o, settings, inputs.open_router)
            } else if let Some(listed) = listed {
                let mut a = account(o);
                let why = a.models.first().and_then(|m| m.hint.clone());
                a.models = listed
                    .iter()
                    .map(|m| {
                        if why.is_none() {
                            m.clone()
                        } else {
                            Model {
                                hint: why.clone(),
                                ..m.clone()
                            }
                        }
                    })
                    .collect();
                a
            } else {
                account(o)
            }
        })
        .collect();
    let usable = |choice: &ModelChoice| -> Option<ModelChoice> {
        let account = accounts.iter().find(|a| a.id == choice.account)?;
        let known = choice
            .model
            .as_ref()
            .is_none_or(|m| account.models.iter().any(|x| &x.id == m && x.hint.is_none()));
        Some(if known {
            choice.clone()
        } else {
            ModelChoice::account(choice.account.clone())
        })
    };
    let has = |id: &str| accounts.iter().any(|a| a.id == id);
    let fallback = Some(settings.default_model.as_str())
        .filter(|d| has(d))
        .or(inputs.automatic.filter(|a| has(a)))
        .or_else(|| {
            accounts
                .iter()
                .find(|a| a.models.iter().any(|m| m.hint.is_none()))
                .map(|a| a.id.as_str())
        })
        .map(ModelChoice::account);
    let defaults = ANSWERED
        .iter()
        .filter_map(|mode| {
            let picked = inputs
                .chosen
                .iter()
                .find(|(m, _)| m == mode)
                .and_then(|(_, c)| usable(c));
            picked.or_else(|| fallback.clone()).map(|c| ((*mode).to_owned(), c))
        })
        .collect();
    let favorites = settings
        .chat_favorites
        .iter()
        .filter(|f| usable(f).as_ref() == Some(*f))
        .cloned()
        .collect();
    let mut recent: Vec<ModelChoice> = Vec::new();
    for r in inputs.recent {
        if usable(r).as_ref() == Some(r) && r.model.is_some() && !recent.contains(r) && recent.len() < 5 {
            recent.push(r.clone());
        }
    }
    Models {
        accounts,
        defaults,
        favorites,
        recent,
    }
}

/// A fetch of OpenRouter's public list: its body, or nothing.
pub type Fetch = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync>;

/// `OpenRouterModels`: the public list, kept for six hours; a failed or empty fetch keeps the last good one.
pub struct OpenRouterList {
    fetch: Fetch,
    fresh_ms: i64,
    clock: fn() -> i64,
    state: tokio::sync::Mutex<(Option<Vec<Model>>, i64)>,
}

impl std::fmt::Debug for OpenRouterList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenRouterList")
            .field("fresh_ms", &self.fresh_ms)
            .finish_non_exhaustive()
    }
}

impl OpenRouterList {
    pub fn new(fetch: Fetch) -> Self {
        Self::with_clock(fetch, 6 * 3600 * 1000, crate::tasks::store::now_ms)
    }

    pub fn with_clock(fetch: Fetch, fresh_ms: i64, clock: fn() -> i64) -> Self {
        Self {
            fetch,
            fresh_ms,
            clock,
            state: tokio::sync::Mutex::new((None, i64::MIN / 2)),
        }
    }

    /// `all`: the list, fetched again once it is six hours old.
    pub async fn all(&self) -> Option<Vec<Model>> {
        let mut state = self.state.lock().await;
        let now = (self.clock)();
        if state.0.is_none() || now - state.1 > self.fresh_ms {
            state.1 = now;
            if let Some(models) = (self.fetch)()
                .await
                .and_then(|b| parse(&b).ok())
                .filter(|m| !m.is_empty())
            {
                state.0 = Some(models);
            }
        }
        state.0.clone()
    }
}

/// `parse`: OpenRouter's list as the menu shows it, free models first, then by name. A body without `data` lists
/// nothing; one that isn't an object, or whose `data` isn't a list, is refused.
#[allow(
    clippy::result_unit_err,
    reason = "Kotlin's parse throws without a reason the caller uses"
)]
pub fn parse(body: &str) -> Result<Vec<Model>, ()> {
    let value: Value = serde_json::from_str(body).map_err(|_| ())?;
    let object = value.as_object().ok_or(())?;
    let Some(data) = object.get("data") else {
        return Ok(Vec::new());
    };
    let data = data.as_array().ok_or(())?;
    let mut models: Vec<Model> = Vec::new();
    for model in data.iter().filter_map(Value::as_object).filter_map(model) {
        if !models.iter().any(|m| m.id == model.id) {
            models.push(model);
        }
    }
    models.sort_by(|a, b| {
        (!a.free)
            .cmp(&!b.free)
            .then_with(|| kotlin::compare(&a.label.to_lowercase(), &b.label.to_lowercase()))
    });
    Ok(models)
}

/// `jsonPrimitive.contentOrNull`: a string's text, a number's or boolean's literal; nothing for null, a list or an
/// object.
fn content(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn contents(value: Option<&Value>) -> Vec<String> {
    value.and_then(Value::as_array).map_or_else(Vec::new, |items| {
        items.iter().filter_map(|i| content(Some(i))).collect()
    })
}

fn valid_id(id: &str) -> bool {
    (3..=200).contains(&kotlin::utf16_len(id))
        && id
            .encode_utf16()
            .all(|u| kotlin::unit_is_letter_or_digit(u) || "/:._-".encode_utf16().any(|c| c == u))
}

fn model(o: &serde_json::Map<String, Value>) -> Option<Model> {
    let id = content(o.get("id")).filter(|id| valid_id(id))?;
    let architecture = o.get("architecture").and_then(Value::as_object);
    let outputs = contents(architecture.and_then(|a| a.get("output_modalities")));
    if !outputs.is_empty() && !outputs.iter().any(|o| o == "text") {
        return None;
    }
    let inputs = contents(architecture.and_then(|a| a.get("input_modalities")));
    let parameters = contents(o.get("supported_parameters"));
    let pricing = o.get("pricing").and_then(Value::as_object);
    let price = |key: &str| content(pricing.and_then(|p| p.get(key))).and_then(|t| Decimal::parse(&t));
    let free = id.ends_with(":free");
    let price = match (price("prompt"), price("completion")) {
        (Some(input), Some(output)) if !free && !input.negative() && !output.negative() => Some(format!(
            "${} in · ${} out per M",
            per_million(input)?,
            per_million(output)?
        )),
        _ => None,
    };
    let name = content(o.get("name")).unwrap_or_else(|| id.clone());
    let name = kotlin::take(kotlin::trim(name.strip_suffix("(free)").unwrap_or(&name)), 80).into_owned();
    let context = content(o.get("context_length"))
        .and_then(|c| kotlin::to_long(&c).ok().flatten())
        .and_then(|c| i32::try_from(c).ok())
        .filter(|c| *c > 0);
    let has = |list: &[String], what: &str| list.iter().any(|p| p == what);
    Some(Model {
        label: name,
        hint: None,
        description: content(o.get("description")).and_then(|d| first_sentence(&d)),
        context,
        reasoning: has(&parameters, "reasoning") || has(&parameters, "include_reasoning"),
        tools: has(&parameters, "tools"),
        vision: has(&inputs, "image"),
        free,
        price,
        section: Some(if free { "free" } else { "paid" }.into()),
        id,
    })
}

/// `[text](link)` as `text`, as `LINK` replaces it.
fn unlink(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let linked = after.find(']').filter(|close| *close > 0).and_then(|close| {
            let target = after[close + 1..].strip_prefix('(')?;
            let end = target.find(')')?;
            Some((&after[..close], &target[end + 1..]))
        });
        if let Some((words, tail)) = linked {
            out.push_str(words);
            rest = tail;
        } else {
            out.push('[');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `firstSentence`: the description's first sentence, plain, at most 140 characters.
fn first_sentence(text: &str) -> Option<String> {
    let plain = unlink(text).replace("**", "").replace('\n', " ");
    let plain = kotlin::trim(&plain);
    if plain.is_empty() {
        return None;
    }
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r');
    let mut end = plain.len();
    let mut previous = None;
    for (at, c) in plain.char_indices() {
        if space(c) && matches!(previous, Some('.' | '!' | '?')) {
            end = at;
            break;
        }
        previous = Some(c);
    }
    let sentence = kotlin::trim(&plain[..end]);
    Some(if kotlin::utf16_len(sentence) <= 140 {
        sentence.to_owned()
    } else {
        format!(
            "{}…",
            kotlin::take(sentence, 139).trim_end_matches(kotlin::is_whitespace)
        )
    })
}

/// A `BigDecimal`: `unscaled × 10^-scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Decimal {
    unscaled: i128,
    scale: i32,
}

impl Decimal {
    /// `toBigDecimalOrNull()`: an optional sign, digits with an optional point, an optional exponent.
    fn parse(text: &str) -> Option<Self> {
        let (mantissa, exponent) = match text.find(['e', 'E']) {
            Some(at) => (&text[..at], text[at + 1..].parse::<i32>().ok()?),
            None => (text, 0),
        };
        let (negative, digits) = match mantissa.as_bytes().first()? {
            b'-' => (true, &mantissa[1..]),
            b'+' => (false, &mantissa[1..]),
            _ => (false, mantissa),
        };
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        if whole.is_empty() && fraction.is_empty()
            || !(whole.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        let mut unscaled: i128 = 0;
        for b in whole.bytes().chain(fraction.bytes()) {
            unscaled = unscaled.checked_mul(10)?.checked_add(i128::from(b - b'0'))?;
        }
        let scale = i32::try_from(fraction.len()).ok()?.checked_sub(exponent)?;
        if !(-30..=60).contains(&scale) {
            return None;
        }
        Some(Self {
            unscaled: if negative { -unscaled } else { unscaled },
            scale,
        })
    }

    const fn negative(self) -> bool {
        self.unscaled < 0
    }

    /// `setScale(scale, HALF_UP)`.
    fn rescale(self, scale: i32) -> Option<Self> {
        let diff = scale - self.scale;
        if diff >= 0 {
            let factor = 10_i128.checked_pow(u32::try_from(diff).ok()?)?;
            return Some(Self {
                unscaled: self.unscaled.checked_mul(factor)?,
                scale,
            });
        }
        let factor = 10_i128.checked_pow(u32::try_from(-diff).ok()?)?;
        let (q, r) = (self.unscaled / factor, self.unscaled % factor);
        let up = r.abs() * 2 >= factor;
        let q = if up { q + self.unscaled.signum() } else { q };
        Some(Self { unscaled: q, scale })
    }

    /// `stripTrailingZeros()`.
    fn stripped(mut self) -> Self {
        if self.unscaled == 0 {
            return Self { unscaled: 0, scale: 0 };
        }
        while self.unscaled % 10 == 0 {
            self.unscaled /= 10;
            self.scale -= 1;
        }
        self
    }

    /// `this >= 1`.
    fn at_least_one(self) -> bool {
        match u32::try_from(self.scale) {
            Ok(scale) => 10_i128.checked_pow(scale).is_none_or(|one| self.unscaled >= one),
            Err(_) => self.unscaled > 0,
        }
    }

    /// `toPlainString()`.
    fn plain(self) -> String {
        let sign = if self.unscaled < 0 { "-" } else { "" };
        let digits = self.unscaled.unsigned_abs().to_string();
        let Ok(scale) = usize::try_from(self.scale) else {
            let zeros = usize::try_from(-i64::from(self.scale)).unwrap_or(0);
            return format!("{sign}{digits}{}", "0".repeat(zeros));
        };
        if scale == 0 {
            return format!("{sign}{digits}");
        }
        let padded = format!("{}{digits}", "0".repeat((scale + 1).saturating_sub(digits.len())));
        let (whole, fraction) = padded.split_at(padded.len() - scale);
        format!("{sign}{whole}.{fraction}")
    }
}

/// `perMillion`: a price per token as dollars per million tokens: three places under a dollar, two above.
fn per_million(per_token: Decimal) -> Option<String> {
    let m = Decimal {
        scale: per_token.scale - 6,
        ..per_token
    };
    let rounded = if m.at_least_one() { m.rescale(2)? } else { m.rescale(3)? };
    let stripped = rounded.stripped();
    let shown = if stripped.scale < 2 && stripped.at_least_one() {
        stripped.rescale(2)?
    } else {
        stripped
    };
    Some(shown.plain())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_read_as_kotlin_writes_them() {
        let cases = [
            ("0.000001", "1.00"),
            ("0.0000025", "2.50"),
            ("0.00000015", "0.15"),
            ("0.0000000001", "0"),
            ("0", "0"),
            ("0.00001234", "12.34"),
            ("1e-6", "1.00"),
            ("0.0000001", "0.1"),
            ("0.00000000125", "0.001"),
            ("0.01", "10000.00"),
        ];
        for (input, shown) in cases {
            let parsed = Decimal::parse(input).expect(input);
            assert_eq!(per_million(parsed).as_deref(), Some(shown), "{input}");
        }
    }

    #[test]
    fn links_lose_their_targets() {
        assert_eq!(unlink("See [the docs](https://x.test) now."), "See the docs now.");
        assert_eq!(unlink("[] (x) [a](b"), "[] (x) [a](b");
        assert_eq!(first_sentence("**Fast** model. More."), Some("Fast model.".into()));
    }
}
