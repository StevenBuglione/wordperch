use super::{Fact, Sql};

pub(crate) const ALOUD_HISTORY: &[(u64, &[&str])] = &[(
    super::READING_ALOUD_RECEIPTS,
    &[
        "INSERT INTO speech_receipt VALUES('alice','aloud-1','harbor','server','voices.test:8880','voices.test:8880','owner',12,1450,1700008900,1700009000)",
    ],
)];

pub(crate) const ALOUD_FACTS: &[Fact] = &[Fact {
    name: "what a voice service was given to read aloud",
    since: super::READING_ALOUD_RECEIPTS,
    sql: Sql::Same("SELECT * FROM speech_receipt ORDER BY principal_id, id"),
}];
