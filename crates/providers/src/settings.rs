use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_intelligence_api::Hosts;
use wordperch_intelligence_api::preferences::{PreferencesCalls, Stored};
use wordperch_intelligence_api::settings::SettingsCalls;
pub use wordperch_intelligence_api::settings::{DEFAULT_FREE_MODEL, ReaderOpenCode, is_free_model};
use wordperch_store::{Result, Sqlite};

const PROGRAM_VOICE: &str = "ai.program_voice";
const REFUSED: &str = "ai.refused";

#[derive(Clone, Copy)]
pub struct Settings {
    pub claude_readers: fn(&Connection) -> Result<bool>,
    pub codex_operator: fn(&Connection) -> Result<Option<String>>,
    pub codex_voice: fn(&Connection) -> Result<Option<String>>,
    pub reader_open_code: fn(&Connection) -> Result<ReaderOpenCode>,
    pub preferences: fn(&Connection, &str) -> Result<Stored>,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Settings")
    }
}

impl Settings {
    #[must_use]
    pub fn of<I>() -> Self
    where
        I: Hosts<Sqlite> + SettingsCalls<Sqlite, I> + PreferencesCalls<Sqlite, I>,
    {
        Self {
            claude_readers: |db| <I as SettingsCalls<Sqlite, I>>::claude_readers(db),
            codex_operator: |db| <I as SettingsCalls<Sqlite, I>>::codex_operator(db),
            codex_voice: |db| <I as SettingsCalls<Sqlite, I>>::codex_voice(db),
            reader_open_code: |db| <I as SettingsCalls<Sqlite, I>>::reader_open_code(db),
            preferences: |db, reader| <I as PreferencesCalls<Sqlite, I>>::read(db, reader),
        }
    }
}

fn value(db: &Connection, name: &str) -> Result<Option<String>> {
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
