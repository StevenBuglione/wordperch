use std::collections::BTreeMap;

use crate::readers::Rows;

pub(crate) fn after_a_restore(mut facts: BTreeMap<&'static str, Rows>) -> BTreeMap<&'static str, Rows> {
    if let Some(rows) = facts.get_mut("AI installs under way") {
        rows.clear();
    }
    facts
}
