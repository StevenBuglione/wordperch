use std::collections::BTreeSet;

use wordperch_creations_api::Need;
use wordperch_creations_api::format::{Creation, Deed, Does, Source, Then, When};

use crate::check::sources;
use crate::walk::Used;

pub(crate) fn only_lines(creation: &Creation) -> bool {
    let writes = |then: &Then| matches!(then.does, Deed::Write { .. });
    let asks = |when: &When| match when {
        When::Event { kind, .. } => sources::event_need(kind) == Some(Need::Notes),
        When::Time { .. } | When::Press { .. } => false,
    };
    let looks = |source: &&Source| sources::need(source) == Some(Need::Notes);
    let rules = creation.rules.iter();
    rules.clone().flat_map(|rule| &rule.then).any(writes)
        && !rules.flat_map(|rule| &rule.when).any(asks)
        && !Used::by(creation).sources.iter().any(looks)
}

pub(crate) fn needs(creation: &Creation) -> Vec<Need> {
    let used = Used::by(creation);
    let mut needs: BTreeSet<Need> = used.sources.iter().filter_map(|source| sources::need(source)).collect();
    let books = used.sources.contains(&&Source::Books);
    if books && used.fields.iter().any(|field| sources::reads_reading(field)) {
        needs.insert(Need::Reading);
    }
    for rule in &creation.rules {
        for when in &rule.when {
            if let When::Event { kind, .. } = when {
                needs.extend(sources::event_need(kind));
            }
        }
        if rule.work.iter().any(|step| matches!(step.does, Does::Ask(_))) {
            needs.insert(Need::Ask);
        }
        if rule.then.iter().any(|then| matches!(then.does, Deed::Write { .. })) {
            needs.extend([Need::Books, Need::Reading, Need::Notes]);
        }
        needs.extend(rule.then.iter().filter_map(|then| match then.does {
            Deed::Message { .. } => Some(Need::Message),
            Deed::Join { .. } => Some(Need::ChangeBooks),
            Deed::Shelve { .. } => Some(Need::Shelve),
            Deed::Write { .. } => Some(Need::Write),
            Deed::Send { .. } => Some(Need::Send),
            Deed::Put { .. } | Deed::Set { .. } => None,
        }));
    }
    needs.into_iter().collect()
}
