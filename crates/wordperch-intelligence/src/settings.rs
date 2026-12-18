//! The owner's server-wide choices (Kotlin `admin/ServerSettings.kt`) and which AI providers the environment lists
//! (`AccountRoutes.fromEnvironment`, `openRouterRoute`), read the way `GET`/`PUT /admin/settings` read them.
//!
//! Kotlin keeps readers' AI routes in memory (S19, `LibrarySetup.accounts`) and rebuilds them after a change; Rust reads
//! the `ai.*` settings on every request instead, and the caller asks Kotlin to rebuild its own (hook `accounts`).

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::Result;
use wordperch_domain::kotlin;

const SIGN_IN_COVERS: &str = "sign_in_covers";
const NAME: &str = "server_name";
const OFFLINE_CACHE: &str = "offline_cache_gb";
const LENDING: &str = "lending";
const CLAUDE_READERS: &str = "ai.claude_readers";
const CODEX_OPERATOR: &str = "ai.codex_operator";
const READER_OPENCODE: &str = "ai.reader_opencode";
const FREE_MODEL: &str = "ai.reader_opencode.free_model";
const CODEX_VOICE: &str = "ai.codex_voice";

pub const DEFAULT_SERVER_NAME: &str = "Home Library";
pub const DEFAULT_OFFLINE_CACHE_GB: i64 = 5;
pub const OFFLINE_CACHE_CHOICES: [i64; 7] = [1, 2, 5, 10, 20, 50, 100];
/// The free model #17 verified live.
pub const DEFAULT_FREE_MODEL: &str = "meta/muse-ember-1.1:free";

/// Readers' own OpenCode (`ReaderOpenCode`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderOpenCode {
    pub on: bool,
    pub free_model: String,
    pub fixed: bool,
}

/// What `GET /admin/settings` answers (`ServerSettingsBody`).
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

/// `ReaderOpenCodeChange`.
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

/// `ServerSettingsChange`: each value left out stays as it is.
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

pub fn value(db: &Connection, name: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM server_setting WHERE name=?", [name], |row| {
            row.get(0)
        })
        .optional()?)
}

fn put(db: &Connection, name: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![name, value],
    )?;
    Ok(())
}

/// Kotlin's `toBooleanStrictOrNull()`.
#[expect(clippy::needless_pass_by_value, reason = "read straight from `value`")]
fn strict_bool(text: Option<String>) -> Option<bool> {
    match text.as_deref() {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    }
}

pub fn codex_operator(db: &Connection) -> Result<Option<String>> {
    value(db, CODEX_OPERATOR)
}

/// The operator, while the owner also has their ChatGPT voice through Codex on (#170); otherwise `None`.
pub fn codex_voice(db: &Connection) -> Result<Option<String>> {
    let Some(operator) = codex_operator(db)? else {
        return Ok(None);
    };
    Ok((strict_bool(value(db, CODEX_VOICE)?) == Some(true)).then_some(operator))
}

/// The owner's choice for readers' own OpenCode: off, on the default free model, on a fresh server.
pub fn reader_open_code(db: &Connection) -> Result<ReaderOpenCode> {
    Ok(ReaderOpenCode {
        on: strict_bool(value(db, READER_OPENCODE)?).unwrap_or(false),
        free_model: value(db, FREE_MODEL)?.unwrap_or_else(|| DEFAULT_FREE_MODEL.to_owned()),
        fixed: false,
    })
}

fn offline_cache_gb(db: &Connection) -> Result<i64> {
    let chosen = value(db, OFFLINE_CACHE)?.and_then(|v| kotlin::to_long(&v).ok().flatten());
    Ok(chosen
        .filter(|gb| OFFLINE_CACHE_CHOICES.contains(gb))
        .unwrap_or(DEFAULT_OFFLINE_CACHE_GB))
}

/// `ServerSettings.read`, with what the environment offers and its OpenRouter route, as `settings()` adds them.
pub fn read(db: &Connection, providers: &Providers) -> Result<Body> {
    let operator = codex_operator(db)?;
    let operator_name: Option<String> = match &operator {
        Some(id) => db
            .query_row("SELECT name FROM library_reader WHERE id=?", [id], |row| row.get(0))
            .optional()?,
        None => None,
    };
    let voice = operator.is_some() && strict_bool(value(db, CODEX_VOICE)?) == Some(true);
    let mut open_code = reader_open_code(db)?;
    if let Some(model) = &providers.openrouter {
        open_code = ReaderOpenCode {
            on: true,
            free_model: model.clone(),
            fixed: true,
        };
    }
    Ok(Body {
        sign_in_covers: strict_bool(value(db, SIGN_IN_COVERS)?).unwrap_or(true),
        name: value(db, NAME)?.unwrap_or_else(|| DEFAULT_SERVER_NAME.to_owned()),
        offline_cache_gb: offline_cache_gb(db)?,
        offline_cache_used: db.query_row(
            "SELECT COALESCE(SUM(bytes),0) FROM offline_original WHERE evicted_at IS NULL",
            [],
            |row| row.get(0),
        )?,
        lending: strict_bool(value(db, LENDING)?).unwrap_or(true),
        claude_readers: strict_bool(value(db, CLAUDE_READERS)?).unwrap_or(false),
        claude_offered: providers.claude,
        codex_operator: operator.is_some(),
        codex_operator_name: operator_name,
        codex_offered: providers.codex,
        reader_open_code: open_code,
        codex_voice: voice,
    })
}

/// `isFreeModel`: a model's exact OpenRouter name with the `:free` variant.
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

/// `cleanName`: Java's `\s+` as one space, trimmed, 1 to 60 characters with no control characters.
pub fn clean_name(raw: &str) -> Option<String> {
    let mut tidied = String::with_capacity(raw.len());
    let mut space = false;
    for c in raw.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r') {
            if !space {
                tidied.push(' ');
            }
            space = true;
        } else {
            tidied.push(c);
            space = false;
        }
    }
    let name = kotlin::trim(&tidied);
    (!name.is_empty() && kotlin::utf16_len(name) <= 60 && !name.chars().any(kotlin::is_iso_control))
        .then(|| name.to_owned())
}

/// The readers' OpenCode the change asks for, or `None` when it leaves it as it is.
pub fn open_code_after(db: &Connection, change: &Change) -> Result<Option<ReaderOpenCode>> {
    let Some(asked) = &change.reader_open_code else {
        return Ok(None);
    };
    let now = reader_open_code(db)?;
    let free_model = match &asked.free_model {
        Some(model) => match kotlin::trim(model) {
            "" => DEFAULT_FREE_MODEL.to_owned(),
            trimmed => trimmed.to_owned(),
        },
        None => now.free_model.clone(),
    };
    Ok(Some(ReaderOpenCode {
        on: asked.on.unwrap_or(now.on),
        free_model,
        fixed: false,
    }))
}

/// `ServerSettings.write`: applies `change`, or returns false at the first value that isn't allowed, keeping what it
/// wrote before that as Kotlin does. `reader` is the reader session turning ChatGPT through Codex on.
pub fn write(tx: &Transaction<'_>, change: &Change, reader: Option<&str>, now: i64) -> Result<bool> {
    let name = change.name.as_deref().map(clean_name);
    if matches!(name, Some(None)) {
        return Ok(false);
    }
    if change.codex_operator == Some(true) && reader.is_none() {
        return Ok(false);
    }
    if change.codex_voice == Some(true)
        && change.codex_operator != Some(true)
        && (change.codex_operator == Some(false) || codex_operator(tx)?.is_none())
    {
        return Ok(false);
    }
    match (change.codex_operator, reader) {
        (Some(true), Some(reader)) => put(tx, CODEX_OPERATOR, reader)?,
        (Some(false), _) => {
            tx.execute(
                "DELETE FROM server_setting WHERE name IN (?,?)",
                params![CODEX_OPERATOR, CODEX_VOICE],
            )?;
        }
        _ => {}
    }
    if let Some(voice) = change.codex_voice {
        put(tx, CODEX_VOICE, &voice.to_string())?;
    }
    if change
        .offline_cache_gb
        .is_some_and(|gb| !OFFLINE_CACHE_CHOICES.contains(&i64::from(gb)))
    {
        return Ok(false);
    }
    let open_code = open_code_after(tx, change)?;
    if open_code.as_ref().is_some_and(|o| !is_free_model(&o.free_model)) {
        return Ok(false);
    }
    if let Some(gb) = change.offline_cache_gb {
        put(tx, OFFLINE_CACHE, &gb.to_string())?;
    }
    if let Some(covers) = change.sign_in_covers {
        put(tx, SIGN_IN_COVERS, &covers.to_string())?;
    }
    if let Some(Some(name)) = &name {
        put(tx, NAME, name)?;
    }
    if let Some(claude) = change.claude_readers {
        put(tx, CLAUDE_READERS, &claude.to_string())?;
    }
    if let Some(open_code) = open_code {
        put(tx, FREE_MODEL, &open_code.free_model)?;
        put(tx, READER_OPENCODE, &open_code.on.to_string())?;
    }
    if let Some(lending) = change.lending {
        put(tx, LENDING, &lending.to_string())?;
        if !lending {
            wordperch_library::loans::end_all(tx, now)?;
        }
    }
    Ok(true)
}

/// What `WORDPERCH_AI_PROVIDERS` and the OpenRouter route make of the environment: whether Claude and Codex are
/// listed (`offers`), and the operator's OpenRouter model when OpenRouter is listed with a route that runs.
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
            .map(|n| kotlin::trim(n).to_lowercase())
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

/// What the environment says about readers' AI for the routes Rust answers: the providers it lists, and OpenRouter's
/// API for receipts (`WORDPERCH_OPENROUTER_BASE` in tests), `None` when that address is one Kotlin refuses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiOptions {
    pub providers: Providers,
    pub openrouter_api: Option<String>,
    /// Why Kotlin refuses `WORDPERCH_OPENROUTER_BASE` once a readers' route is built with it, in its words.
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

    /// Why Kotlin fails to build readers' OpenRouter route through OpenCode from the owner's `open_code` while it is
    /// on (`AccountRoutes.fromSettings`): the free model it starts with isn't a route's (`RouterRoute`'s `model`),
    /// or OpenRouter's address is refused. Kotlin's exception then answers the change that turned it on.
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

/// `openRouterRoute`'s model, or `None` when the route can't run (Kotlin then leaves OpenRouter off).
fn route_model(var: &impl Fn(&str) -> Option<String>) -> Option<String> {
    let need = |name: &str| var(name).map(|v| kotlin::trim(&v).to_owned()).filter(|v| !v.is_empty());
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

/// `RouterRoute`'s model rule: `vendor/model` with an optional variant, not OpenRouter's own router, not `latest`.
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

/// `RouterRoute.TAG`: one to three lowercase segments.
fn endpoint_tag(tag: &str) -> bool {
    let parts: Vec<&str> = tag.split('/').collect();
    parts.len() <= 3
        && parts.iter().all(|p| {
            p.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
        })
}

/// Whether `raw` is a Java `BigDecimal` more than 0 and at most 1.
fn ceiling_allowed(raw: &str) -> bool {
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
    // The power of ten of the leading significant digit.
    let top = length - 1 + exponent - fraction_length;
    top < 0 || (top == 0 && significant.trim_end_matches('0') == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_tidied_like_kotlin() {
        assert_eq!(clean_name("  Home \t\n Library "), Some("Home Library".into()));
        assert_eq!(clean_name("\u{A0}Den\u{A0}"), Some("Den".into()));
        assert_eq!(clean_name("   "), None);
        assert_eq!(clean_name("a\u{7}b"), None);
        assert_eq!(clean_name(&"x".repeat(61)), None);
    }

    #[test]
    fn free_models_and_routes() {
        assert!(is_free_model("meta/muse-ember-1.1:free"));
        assert!(!is_free_model("meta/muse-ember-1.1"));
        assert!(!is_free_model("/x:free"));
        assert!(route_model_allowed("meta/muse:free"));
        assert!(!route_model_allowed("OpenRouter/auto:free"));
        assert!(!route_model_allowed("meta/m-latest"));
        assert!(!route_model_allowed("meta/m:Free"));
    }

    #[test]
    fn a_route_kotlin_cant_build_is_refused_in_its_words() {
        let options = |base: Option<&str>| AiOptions {
            openrouter_refused: base.and_then(|b| {
                crate::openrouter::api_refusal(&|name: &str| {
                    (name == "WORDPERCH_OPENROUTER_BASE").then(|| b.to_owned())
                })
            }),
            ..AiOptions::default()
        };
        let open_code = |on: bool, model: &str| ReaderOpenCode {
            on,
            free_model: model.to_owned(),
            fixed: false,
        };
        assert_eq!(
            options(None).open_code_refusal(&open_code(true, "meta/muse:free")),
            None
        );
        assert_eq!(
            options(None).open_code_refusal(&open_code(false, "openrouter/auto:free")),
            None
        );
        assert_eq!(
            options(None).open_code_refusal(&open_code(true, "openrouter/auto:free")),
            Some("model")
        );
        // A model that isn't free starts from the default one.
        assert_eq!(
            options(None).open_code_refusal(&open_code(true, "openrouter/auto")),
            None
        );
        let refused = options(Some("http://example.com"));
        assert_eq!(
            refused.open_code_refusal(&open_code(true, "meta/muse:free")),
            Some("OpenRouter needs https")
        );
        assert_eq!(
            refused.open_code_refusal(&open_code(true, "openrouter/auto:free")),
            Some("model")
        );
    }

    #[test]
    fn ceilings_read_as_java_decimals() {
        for good in ["0.01", "1", "1.000", ".5", "1.", "+0.5", "1e0", "10e-1", "0.0001E2"] {
            assert!(ceiling_allowed(good), "{good}");
        }
        for bad in [
            "0",
            "5.",
            "-0.5",
            "1.01",
            "2",
            "1e1",
            "abc",
            "",
            ".",
            "1e",
            "0x1",
            "NaN",
            "1f",
            "1e99999999999",
        ] {
            assert!(!ceiling_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn providers_come_from_the_environment() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| (*v).to_owned())
        };
        assert_eq!(Providers::read(&env(&[])), Providers::default());
        let listed = Providers::read(&env(&[
            ("WORDPERCH_AI_PROVIDERS", " Claude ,codex,openrouter"),
            ("WORDPERCH_OPENROUTER_MODEL", "meta/m:free"),
            ("WORDPERCH_OPENROUTER_ENDPOINT", "meta"),
            ("WORDPERCH_OPENROUTER_CEILING_USD", "0.01"),
        ]));
        assert_eq!(
            listed,
            Providers {
                claude: true,
                codex: true,
                openrouter: Some("meta/m:free".into())
            }
        );
        let no_ceiling = Providers::read(&env(&[("WORDPERCH_AI_PROVIDERS", "openrouter")]));
        assert_eq!(no_ceiling.openrouter, None);
    }
}
