use std::collections::BTreeSet;

use wordperch_creations_api::Need;
use wordperch_creations_api::format::{Creation, Deed, Does, Source, When};

use crate::check::sources;
use crate::walk::Used;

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
        needs.extend(rule.then.iter().filter_map(|then| match then.does {
            Deed::Message { .. } => Some(Need::Message),
            Deed::Join { .. } => Some(Need::ChangeBooks),
            Deed::Shelve { .. } => Some(Need::Shelve),
            Deed::Send { .. } => Some(Need::Send),
            Deed::Put { .. } | Deed::Set { .. } => None,
        }));
    }
    needs.into_iter().collect()
}
