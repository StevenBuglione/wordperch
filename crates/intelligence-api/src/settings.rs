use crate::Hosts;
use crate::config::Config;
use serde::{Deserialize, Serialize};
use wordperch_core::db::Db;
use wordperch_core::utf16;

pub const DEFAULT_FREE_MODEL: &str = "meta/muse-ember-1.1:free";

#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Body {
    pub sign_in_covers: bool,
    pub name: String,
    pub offline_cache_gb: i64,
    pub offline_cache_used: i64,
    pub lending: bool,
    pub claude_readers: bool,
    pub claude_offered: bool,
    pub codex_operator: bool,
    pub codex_operator_name: Option<String>,
    pub codex_offered: bool,
    pub reader_open_code: ReaderOpenCode,
    pub codex_voice: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub sign_in_covers: Option<bool>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub offline_cache_gb: Option<i32>,
    #[serde(default)]
    pub lending: Option<bool>,
    #[serde(default)]
    pub claude_readers: Option<bool>,
    #[serde(default)]
    pub codex_operator: Option<bool>,
    #[serde(default)]
    pub reader_open_code: Option<OpenCodeChange>,
    #[serde(default)]
    pub codex_voice: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiOptions {
    pub providers: Providers,
    pub openrouter_api: Option<String>,
    pub openrouter_refused: Option<&'static str>,
}

impl AiOptions {
    pub fn read(var: &impl Fn(&str) -> Option<String>) -> Self {
        Self {
            providers: Providers::read(var),
            openrouter_api: crate::openrouter::Addresses::read(var).ok().map(|a| a.api),
            openrouter_refused: crate::openrouter::api_refusal(var),
        }
    }

    pub fn open_code_refusal(&self, open_code: &ReaderOpenCode) -> Option<&'static str> {
        if !open_code.on {
            return None;
        }
        let first = if is_free_model(&open_code.free_model) {
            open_code.free_model.as_str()
        } else {
            DEFAULT_FREE_MODEL
        };
        if route_model_allowed(first) {
            self.openrouter_refused
        } else {
            Some("model")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderOpenCode {
    pub on: bool,
    pub free_model: String,
    pub fixed: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenCodeChange {
    #[serde(default)]
    pub on: Option<bool>,
    #[serde(default)]
    pub free_model: Option<String>,
    #[serde(default)]
    pub fixed: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Providers {
    pub claude: bool,
    pub codex: bool,
    pub openrouter: Option<String>,
}

impl Providers {
    pub fn read(var: &impl Fn(&str) -> Option<String>) -> Self {
        let raw = var("WORDPERCH_AI_PROVIDERS").unwrap_or_default();
        let named: Vec<String> = raw
            .split(',')
            .map(|n| utf16::trim(n).to_lowercase())
            .filter(|n| !n.is_empty())
            .collect();
        let listed = |id: &str| named.iter().any(|n| n == id);
        Self {
            claude: listed("claude"),
            codex: listed("codex"),
            openrouter: if listed("openrouter") { route_model(var) } else { None },
        }
    }
}

pub fn is_free_model(id: &str) -> bool {
    let Some(name) = id.strip_suffix(":free") else {
        return false;
    };
    let Some((vendor, model)) = name.split_once('/') else {
        return false;
    };
    let part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_alphanumeric())
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    part(vendor) && part(model)
}

pub fn route_model_allowed(model: &str) -> bool {
    let Some((vendor, rest)) = model.split_once('/') else {
        return false;
    };
    let (name, variant) = match rest.split_once(':') {
        Some((name, variant)) => (name, Some(variant)),
        None => (rest, None),
    };
    let part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_alphanumeric())
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    let variant_ok =
        variant.is_none_or(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
    part(vendor)
        && part(name)
        && variant_ok
        && !model.to_lowercase().starts_with("openrouter/")
        && !model.to_lowercase().ends_with("latest")
}

pub fn route_model(var: &impl Fn(&str) -> Option<String>) -> Option<String> {
    let need = |name: &str| var(name).map(|v| utf16::trim(&v).to_owned()).filter(|v| !v.is_empty());
    let model = need("WORDPERCH_OPENROUTER_MODEL")?;
    let endpoint = need("WORDPERCH_OPENROUTER_ENDPOINT")?;
    let ceiling = need("WORDPERCH_OPENROUTER_CEILING_USD")?;
    let runs = ceiling_allowed(&ceiling)
        && endpoint != "*"
        && model.ends_with(":free")
        && route_model_allowed(&model)
        && endpoint_tag(&endpoint);
    runs.then_some(model)
}

pub fn ceiling_allowed(raw: &str) -> bool {
    let (negative, body) = match raw.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, raw.strip_prefix('+').unwrap_or(raw)),
    };
    let (mantissa, exponent) = match body.split_once(['e', 'E']) {
        Some((m, e)) => {
            let digits = e.strip_prefix(['+', '-']).unwrap_or(e);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            match e.parse::<i32>() {
                Ok(e) => (m, i64::from(e)),
                Err(_) => return false,
            }
        }
        None => (body, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    if (whole.is_empty() && fraction.is_empty()) || !digits(whole) || !digits(fraction) {
        return false;
    }
    let all = format!("{whole}{fraction}");
    let significant = all.trim_start_matches('0');
    if significant.is_empty() || negative {
        return false;
    }
    let length = i64::try_from(significant.len()).unwrap_or(i64::MAX);
    let fraction_length = i64::try_from(fraction.len()).unwrap_or(i64::MAX);
    let top = length - 1 + exponent - fraction_length;
    top < 0 || (top == 0 && significant.trim_end_matches('0') == "1")
}

pub fn endpoint_tag(tag: &str) -> bool {
    let parts: Vec<&str> = tag.split('/').collect();
    parts.len() <= 3
        && parts.iter().all(|p| {
            p.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
        })
}

pub trait SettingsCalls<D: Db, I: Hosts<D>> {
    fn claude_readers(db: &D::Conn) -> Result<bool, D::Failure>;
    fn codex_operator(db: &D::Conn) -> Result<Option<String>, D::Failure>;
    fn codex_voice(db: &D::Conn) -> Result<Option<String>, D::Failure>;
    fn read(db: &D::Conn, providers: &Providers) -> Result<Body, D::Failure>;
    fn chosen_providers(db: &D::Conn) -> Result<Vec<String>, D::Failure>;
    fn reader_open_code(db: &D::Conn) -> Result<ReaderOpenCode, D::Failure>;
    fn write<C: Config<D>>(tx: &D::Tx<'_>, change: &Change, reader: Option<&str>, now: i64)
    -> Result<bool, D::Failure>;
}
