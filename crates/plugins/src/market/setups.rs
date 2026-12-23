use wordperch_plugins_api::market::{Setup, SetupState};
use wordperch_store::StoreError;
use wordperch_store::rusqlite::{self, params};

use super::{Market, now};
use crate::registry::Error;

fn setup(row: &rusqlite::Row<'_>) -> rusqlite::Result<Setup> {
    let state: String = row.get(3)?;
    Ok(Setup {
        plugin: row.get(0)?,
        program: row.get(1)?,
        asked_by: row.get(2)?,
        state: match state.as_str() {
            "running" => SetupState::Running,
            "ready" => SetupState::Ready,
            _ => SetupState::Stopped,
        },
        problem: row.get(4)?,
    })
}

impl Market {
    pub fn setups(&self) -> Result<Vec<Setup>, Error> {
        self.store.read(|db| {
            let mut statement =
                db.prepare("SELECT plugin_id, program, asked_by, state, problem FROM plugin_setup ORDER BY plugin_id")?;
            let rows = statement.query_map([], setup)?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
    }

    pub fn save_setup(&self, setup: &Setup) -> Result<(), Error> {
        let state = match setup.state {
            SetupState::Running => "running",
            SetupState::Stopped => "stopped",
            SetupState::Ready => "ready",
        };
        self.store.write(|db| {
            db.execute(
                "INSERT INTO plugin_setup(plugin_id, program, asked_by, state, problem, updated_at) VALUES (?,?,?,?,?,?)
                 ON CONFLICT(plugin_id) DO UPDATE SET program = excluded.program, asked_by = excluded.asked_by,
                 state = excluded.state, problem = excluded.problem, updated_at = excluded.updated_at",
                params![setup.plugin, setup.program, setup.asked_by, state, setup.problem, now()],
            )?;
            Ok(())
        })
    }

    pub fn forget_setup(&self, plugin: &str) -> Result<(), Error> {
        Ok(self.store.write(|db| {
            db.execute("DELETE FROM plugin_setup WHERE plugin_id = ?", [plugin])?;
            Ok::<_, StoreError>(())
        })?)
    }
}
