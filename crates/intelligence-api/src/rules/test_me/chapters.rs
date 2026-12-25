use super::super::numbers::{Chapter, Numbers, in_paragraphs};
use super::super::returning::{Ask, Cited, Line};
use super::super::scope::Scope;
use super::Kept;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chapters {
    pub limit: Scope,
    pub(super) named: Vec<Chapter>,
    pub(super) path: Vec<Line<Cited>>,
    pub(super) ask: Option<Ask<Cited>>,
}

pub fn chapters(limit: &Scope, kept: Kept<'_>, place: Option<(&str, i32)>, numbers: &Numbers<'_>) -> Chapters {
    let limit = numbers.scope(&in_paragraphs(limit), place);
    Chapters {
        named: numbers.read(&limit, place),
        limit,
        path: kept.told.map_or_else(Vec::new, |told| told.path.clone()),
        ask: kept.ask.cloned(),
    }
}
