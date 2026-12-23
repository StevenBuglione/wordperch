use std::sync::Arc;

use wordperch_harness_api::Supplied;
use wordperch_intelligence_api::providers::accounts::{Answer, Asked};
use wordperch_store::{Error, Result, now};

use super::Accounts;
use crate::providers::agreements::{self, Agreement};
use crate::providers::plugged::voice::OWNER_ONLY;
use crate::providers::questions;
use crate::settings;

impl Accounts {
    fn asking(&self, id: &str) -> Option<(Arc<Supplied>, String)> {
        let supplied = self.wiring.hosting.harnesses.supplied();
        let supplied = supplied.into_iter().find(|one| one.id == id)?;
        let version = questions::version(&supplied)?;
        Some((supplied, version))
    }

    pub fn question(&self, id: &str, reader: &str, owner: bool) -> Result<Option<Asked>> {
        let Some((supplied, version)) = self.asking(id) else {
            return Ok(None);
        };
        self.wiring.store.read(|db| {
            let holder = match settings::program_voice(db, id)? {
                Some(holder) => Some(holder),
                None => settings::codex_operator(db)?,
            };
            let theirs = holder.map_or(owner, |holder| holder == reader);
            if !theirs {
                return Ok(None);
            }
            let held = questions::held(db, reader, id, &version)?;
            let answer = held.map_or(Answer::Waiting, |(_, answer)| answer);
            Ok(questions::asked(&supplied, version, answer))
        })
    }

    pub fn answer_question(&self, id: &str, reader: &str, owner: bool, version: &str, choice: bool) -> Result<()> {
        let shown = self.question(id, reader, owner)?.ok_or(Error::Failure(OWNER_ONLY))?;
        let refused = |suffix| Error::Failure(crate::providers::code(id, suffix));
        let settled = matches!(shown.answer, Answer::Passed(_) | Answer::Elsewhere);
        if shown.version != version || settled {
            return Err(refused("agreement_changed"));
        }
        let supplied = self.asking(id).map(|(supplied, _)| supplied);
        let disclosure = supplied.and_then(|supplied| agreements::of(&supplied.supply));
        self.wiring.store.write(|tx| {
            if let Some(disclosure) = &disclosure
                && agreements::given(tx, reader, id, disclosure)? != Agreement::Given
            {
                return Err(refused("agreement_required"));
            }
            questions::give(tx, reader, id, version, choice, now())
        })
    }
}
