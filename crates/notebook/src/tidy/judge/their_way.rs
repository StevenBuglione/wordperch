use std::collections::BTreeMap;

use serde_json::{Value, json};
use wordperch_notebook_api::PLAIN;

use super::super::answer::{Answer, Note, number};
use super::Judge;
use crate::way;

const MOST_CLASHES: usize = 5;

impl Judge<'_> {
    pub(super) fn marks(&self, note: &Note) -> BTreeMap<String, Value> {
        let made = [(way::CUE, way::cue(&note.cue)), (way::NAME, way::name(&note.name))];
        let drawn = made.into_iter().filter(|_| self.packet.layout != PLAIN);
        drawn
            .filter_map(|(field, text)| Some((field.to_owned(), json!(text?))))
            .collect()
    }

    pub(super) fn clashes(&self, answer: &Answer) -> Vec<(String, String)> {
        let rule = |name: &str| number(name, 'r').and_then(|at| Some((at, self.packet.rules.get(at)?.id.clone())));
        let pairs = answer.clashes.iter().take(MOST_CLASHES);
        pairs
            .filter_map(|pair| Some((rule(&pair.older)?, rule(&pair.newer)?)))
            .filter(|((older, _), (newer, _))| older < newer)
            .map(|((_, older), (_, newer))| (older, newer))
            .collect()
    }
}
