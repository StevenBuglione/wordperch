use wordperch_library_api::fitting::{About, Candidate, NewBook};

use super::author::{Agreement, agreement, split};
use super::{series, title};

pub(super) fn backs(record: &NewBook, about: About, candidate: &Candidate) -> bool {
    let named = match about {
        About::Author => return by(record, std::slice::from_ref(&candidate.name)),
        About::Series => series::by_name(record, &candidate.name).is_some(),
        About::Book => title::alike(&record.title, &candidate.name).is_some(),
    };
    named && by(record, &candidate.authors)
}

fn by(record: &NewBook, authors: &[String]) -> bool {
    agreement(&split(&record.authors), &split(authors)) == Agreement::Same
}
