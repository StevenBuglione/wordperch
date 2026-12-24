use std::collections::BTreeMap;

use wordperch_signals::record::{Field, Level};

pub(crate) type Turn = BTreeMap<&'static str, String>;

fn shown(field: &Field) -> String {
    match field {
        Field::Label(label) => label.as_str().to_owned(),
        Field::Name(name) => name.as_str().to_owned(),
        Field::Number(number) => number.to_string(),
        Field::Flag(_) | Field::Stack(_) | Field::Id(_) | Field::Content(_) => {
            unreachable!("an everyday turn holds {field:?}")
        }
    }
}

pub(crate) fn everyday_turn() -> Turn {
    let records = wordperch_signals::hub::drain().records;
    let turn = records
        .iter()
        .rfind(|record| record.kind().as_str() == "turn" && record.level() == &Level::Everyday);
    let turn = turn.unwrap_or_else(|| unreachable!("no everyday turn in {records:?}"));
    turn.fields()
        .iter()
        .map(|(name, field)| (name.as_str(), shown(field)))
        .collect()
}

pub(crate) fn why(turn: &Turn) -> [Option<&str>; 6] {
    [
        "error.type",
        "wordperch.ai.reason",
        "wordperch.ai.frame",
        "wordperch.ai.plugin",
        "wordperch.ai.plugin.version",
        "wordperch.ai.program.version",
    ]
    .map(|name| turn.get(name).map(String::as_str))
}
