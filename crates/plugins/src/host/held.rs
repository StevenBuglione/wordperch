use std::collections::HashMap;
use std::sync::Arc;

use wordperch_contract::types::PluginStatus;

use super::package::Approved;
use super::{Host, lock};
use crate::state;

pub(super) struct Held<A = Approved> {
    round: u64,
    answers: HashMap<String, (i64, Arc<A>)>,
}

impl<A> Default for Held<A> {
    fn default() -> Self {
        Self {
            round: 0,
            answers: HashMap::new(),
        }
    }
}

impl<A> Held<A> {
    pub(super) fn drop_all(&mut self) {
        self.round += 1;
        self.answers.clear();
    }

    fn at(&self, id: &str, version: i64) -> Option<Arc<A>> {
        let (seen, answer) = self.answers.get(id)?;
        (*seen == version).then(|| Arc::clone(answer))
    }

    fn keep(&mut self, id: &str, round: u64, version: i64, answer: &Arc<A>) {
        if self.round == round {
            self.answers.insert(id.to_owned(), (version, Arc::clone(answer)));
        }
    }
}

impl Host {
    pub(super) fn approved(&self, id: &str) -> Result<Arc<Approved>, Option<PluginStatus>> {
        let store = &self.0.services.store;
        let version = store.data_version().ok();
        let round = {
            let shared = lock(&self.0.shared);
            if let Some(approved) = version.and_then(|version| shared.held.at(id, version)) {
                return Ok(approved);
            }
            shared.held.round
        };
        let (_, package) = self.valid(id).ok_or(None)?;
        let unread = |_| Some(PluginStatus::Failed);
        let record = state::record(store, id).map_err(unread)?;
        let standing = self.standing().map_err(unread)?;
        let approved = Arc::new(Approved::of(package, record, &standing).map_err(Some)?);
        if let Some(version) = version {
            lock(&self.0.shared).held.keep(id, round, version, &approved);
        }
        Ok(approved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_counts_only_for_the_files_and_records_it_was_worked_out_from() {
        let mut held = Held::default();
        let answer = Arc::new("yes");
        held.keep("a", held.round, 7, &answer);
        assert_eq!(held.at("a", 7), Some(Arc::clone(&answer)));
        assert_eq!(held.at("a", 8), None, "the records changed");
        assert_eq!(held.at("b", 7), None, "another plugin");
        let before = held.round;
        held.drop_all();
        assert_eq!(held.at("a", 7), None, "the plugin files changed");
        held.keep("a", before, 7, &answer);
        assert_eq!(held.at("a", 7), None, "it was worked out from the files before");
    }
}
