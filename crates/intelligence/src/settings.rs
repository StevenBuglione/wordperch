use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_core::utf16;
pub use wordperch_intelligence_api::settings::OpenCodeChange;
pub use wordperch_intelligence_api::settings::Providers;
pub use wordperch_intelligence_api::settings::ReaderOpenCode;
pub use wordperch_intelligence_api::settings::is_free_model;
pub use wordperch_intelligence_api::settings::route_model_allowed;
pub use wordperch_intelligence_api::settings::{AiOptions, Body, Change, DEFAULT_FREE_MODEL};
use wordperch_intelligence_api::threads::ACCOUNT_PREFIX;
use wordperch_store::Result;

const SIGN_IN_COVERS: &str = "sign_in_covers";
const NAME: &str = "server_name";
const OFFLINE_CACHE: &str = "offline_cache_gb";
const LENDING: &str = "lending";
const CLAUDE_READERS: &str = "ai.claude_readers";
const CODEX_OPERATOR: &str = "ai.codex_operator";
const READER_OPENCODE: &str = "ai.reader_opencode";
const FREE_MODEL: &str = "ai.reader_opencode.free_model";
const CODEX_VOICE: &str = "ai.codex_voice";
const PROGRAM_VOICE: &str = "ai.program_voice";
const REFUSED: &str = "ai.refused";

pub const DEFAULT_SERVER_NAME: &str = "Home Library";
pub const DEFAULT_OFFLINE_CACHE_GB: i64 = 5;
pub const OFFLINE_CACHE_CHOICES: [i64; 7] = [1, 2, 5, 10, 20, 50, 100];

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

fn refusal(provider: &str, reader: &str) -> String {
    format!("{REFUSED}.{provider}.{reader}")
}

pub fn refused(db: &Connection, provider: &str) -> Result<Vec<String>> {
    let prefix = refusal(provider, "");
    let mut names = db.prepare("SELECT name FROM server_setting WHERE substr(name,1,length(?1))=?1")?;
    let found = names.query_map([&prefix], |row| row.get::<_, String>(0))?;
    let mut readers = Vec::new();
    for name in found {
        readers.extend(name?.strip_prefix(&prefix).map(str::to_owned));
    }
    Ok(readers)
}

pub fn set_refused(db: &Connection, provider: &str, reader: &str, refused: bool) -> Result<()> {
    let name = refusal(provider, reader);
    if refused {
        return put(db, &name, "true");
    }
    db.execute("DELETE FROM server_setting WHERE name=?", [name])?;
    Ok(())
}

pub fn program_voice(db: &Connection, program: &str) -> Result<Option<String>> {
    value(db, &format!("{PROGRAM_VOICE}.{program}"))
}

pub fn set_program_voice(db: &Connection, program: &str, reader: Option<&str>) -> Result<()> {
    let name = format!("{PROGRAM_VOICE}.{program}");
    if let Some(reader) = reader {
        return put(db, &name, reader);
    }
    db.execute("DELETE FROM server_setting WHERE name=?", [name])?;
    Ok(())
}

fn strict_bool(text: Option<&str>) -> Option<bool> {
    match text {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    }
}

pub fn codex_operator(db: &Connection) -> Result<Option<String>> {
    value(db, CODEX_OPERATOR)
}

pub fn codex_voice(db: &Connection) -> Result<Option<String>> {
    let Some(operator) = codex_operator(db)? else {
        return Ok(None);
    };
    Ok((strict_bool(value(db, CODEX_VOICE)?.as_deref()) == Some(true)).then_some(operator))
}

pub fn chosen_providers(db: &Connection) -> Result<Vec<String>> {
    let mut chosen = std::collections::BTreeSet::new();
    if strict_bool(value(db, CLAUDE_READERS)?.as_deref()) == Some(true) {
        chosen.insert("claude".to_owned());
    }
    if codex_operator(db)?.is_some() {
        chosen.insert("codex".to_owned());
    }
    if reader_open_code(db)?.on {
        chosen.insert("openrouter".to_owned());
    }
    let mut choices = db.prepare(
        "SELECT choice->>'$.account' FROM ai_thread WHERE json_valid(choice)
         UNION SELECT one.value->>'$.account' FROM ai_preference,
         json_each(CASE WHEN json_valid(settings) THEN settings ELSE '{}' END, '$.chatFavorites') one",
    )?;
    let accounts = choices.query_map([], |row| row.get::<_, Option<String>>(0))?;
    for account in accounts {
        chosen.extend(account?.and_then(|account| account.strip_prefix(ACCOUNT_PREFIX).map(str::to_owned)));
    }
    Ok(chosen.into_iter().collect())
}

pub fn reader_open_code(db: &Connection) -> Result<ReaderOpenCode> {
    Ok(ReaderOpenCode {
        on: strict_bool(value(db, READER_OPENCODE)?.as_deref()).unwrap_or(false),
        free_model: value(db, FREE_MODEL)?.unwrap_or_else(|| DEFAULT_FREE_MODEL.to_owned()),
        fixed: false,
    })
}

fn offline_cache_gb(db: &Connection) -> Result<i64> {
    let chosen = value(db, OFFLINE_CACHE)?.and_then(|v| utf16::to_long(&v));
    Ok(chosen
        .filter(|gb| OFFLINE_CACHE_CHOICES.contains(gb))
        .unwrap_or(DEFAULT_OFFLINE_CACHE_GB))
}

pub fn read(db: &Connection, providers: &Providers) -> Result<Body> {
    let operator = codex_operator(db)?;
    let operator_name: Option<String> = match &operator {
        Some(id) => db
            .query_row("SELECT name FROM library_reader WHERE id=?", [id], |row| row.get(0))
            .optional()?,
        None => None,
    };
    let voice = operator.is_some() && strict_bool(value(db, CODEX_VOICE)?.as_deref()) == Some(true);
    let mut open_code = reader_open_code(db)?;
    if let Some(model) = &providers.openrouter {
        open_code = ReaderOpenCode {
            on: true,
            free_model: model.clone(),
            fixed: true,
        };
    }
    Ok(Body {
        sign_in_covers: strict_bool(value(db, SIGN_IN_COVERS)?.as_deref()).unwrap_or(false),
        name: value(db, NAME)?.unwrap_or_else(|| DEFAULT_SERVER_NAME.to_owned()),
        offline_cache_gb: offline_cache_gb(db)?,
        offline_cache_used: db.query_row(
            "SELECT COALESCE(SUM(bytes),0) FROM offline_original WHERE evicted_at IS NULL",
            [],
            |row| row.get(0),
        )?,
        lending: strict_bool(value(db, LENDING)?.as_deref()).unwrap_or(true),
        claude_readers: strict_bool(value(db, CLAUDE_READERS)?.as_deref()).unwrap_or(false),
        claude_offered: providers.claude,
        codex_operator: operator.is_some(),
        codex_operator_name: operator_name,
        codex_offered: providers.codex,
        reader_open_code: open_code,
        codex_voice: voice,
    })
}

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
    let name = utf16::trim(&tidied);
    (!name.is_empty() && utf16::utf16_len(name) <= 60 && !name.chars().any(utf16::is_iso_control))
        .then(|| name.to_owned())
}

pub fn open_code_after(db: &Connection, change: &Change) -> Result<Option<ReaderOpenCode>> {
    let Some(asked) = &change.reader_open_code else {
        return Ok(None);
    };
    let now = reader_open_code(db)?;
    let free_model = match &asked.free_model {
        Some(model) => match utf16::trim(model) {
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

pub fn write<C: crate::Config>(tx: &Transaction<'_>, change: &Change, reader: Option<&str>, now: i64) -> Result<bool> {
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
            <C::Loans as wordperch_library_api::loans::Loans<wordperch_store::Sqlite>>::end_all(tx, now)?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordperch_intelligence_api::settings::ceiling_allowed;

    #[test]
    fn names_are_tidied_and_checked() {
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
    fn a_route_that_cant_be_built_is_refused_in_its_words() {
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
