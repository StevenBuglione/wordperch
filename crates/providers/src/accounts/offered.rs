use std::sync::Arc;

use rusqlite::Connection;
use wordperch_agents::recipes::programs::PROGRAMS;

use super::{Entry, Wiring};
use crate::hosting::Hosting;
use crate::readers::OfferedFn;
use crate::settings::Settings;

pub fn allowed(settings: Settings, db: &Connection, id: &str) -> wordperch_store::Result<bool> {
    Ok(match id {
        "claude" => (settings.claude_readers)(db)?,
        "codex" => (settings.codex_operator)(db)?.is_some(),
        _ => true,
    })
}

pub(super) fn permitted(settings: Settings, db: &Connection, all: Vec<Entry>) -> wordperch_store::Result<Vec<Entry>> {
    let mut kept = Vec::new();
    for entry in all {
        if allowed(settings, db, &entry.id)? {
            kept.push(entry);
        }
    }
    Ok(kept)
}

pub(crate) fn connected(hosting: &Hosting, id: &str) -> bool {
    let Some(programs) = hosting.harnesses.connected() else {
        return true;
    };
    PROGRAMS
        .iter()
        .any(|program| program.provider == id && programs.iter().any(|connected| *connected == program.id))
}

pub(super) fn built_in(wiring: &Wiring, id: &'static str) -> OfferedFn {
    let (store, hosting, settings) = (Arc::clone(&wiring.store), wiring.hosting.clone(), wiring.settings);
    Arc::new(move || connected(&hosting, id) && store.read(|db| allowed(settings, db, id)).unwrap_or(false))
}

pub(super) fn open_router(wiring: &Wiring, named: bool) -> OfferedFn {
    let (store, hosting, settings) = (Arc::clone(&wiring.store), wiring.hosting.clone(), wiring.settings);
    let opened = move || store.read(settings.reader_open_code).is_ok_and(|choice| choice.on);
    Arc::new(move || connected(&hosting, "openrouter") && (named || opened()))
}

pub(super) fn plugged(hosting: &Hosting, id: &str) -> OfferedFn {
    let (harnesses, id) = (Arc::clone(&hosting.harnesses), id.to_owned());
    Arc::new(move || harnesses.supplied().iter().any(|supplied| supplied.id == id))
}
