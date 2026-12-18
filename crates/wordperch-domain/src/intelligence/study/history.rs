//! `StudyHistory`: a reader's quiz record for one edition. Only the active round keeps passages; a finished round
//! leaves counts and the kinds of question missed.

use serde::Deserialize;

use super::{StudyPage, StudyRecord, StudyRequest};

/// `StudyHistory`, as `reader_study.state` holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StudyHistory {
    pub record: StudyRecord,
    pub active: Option<StudyPage>,
    pub revision: i32,
    pub last_session: Option<String>,
}

/// A graded answer: the history to keep and the page to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub history: StudyHistory,
    pub page: StudyPage,
}

impl StudyHistory {
    /// `summary()`: the record, with how far the active round has come.
    pub fn summary(&self) -> StudyRecord {
        let (pending, total) = self
            .active
            .as_ref()
            .map_or((0, 0), |a| (a.results.len(), a.questions.len()));
        StudyRecord {
            pending: i32::try_from(pending).unwrap_or(i32::MAX),
            total: i32::try_from(total).unwrap_or(i32::MAX),
            ..self.record.clone()
        }
    }

    /// `answer(input)`: the reader's picks for the active round's next question, graded. A reply that raced a retry
    /// on another device gets the page as it stands. `Err` is `invalid_question`.
    pub fn answer(&self, input: &StudyRequest) -> Result<Answered, &'static str> {
        const INVALID: &str = "invalid_question";
        let page = self.active.as_ref().ok_or(INVALID)?;
        let index = usize::try_from(input.index).map_err(|_| INVALID)?;
        if input.session != page.session || index >= page.questions.len() || index > page.results.len() {
            return Err(INVALID);
        }
        if index < page.results.len() {
            return Ok(Answered {
                history: self.clone(),
                page: page.clone(),
            });
        }
        let q = &page.questions[index];
        let recall = q.options.len() == 1;
        let limit = if recall { 2 } else { q.options.len() };
        let distinct = input
            .picks
            .iter()
            .enumerate()
            .all(|(i, p)| !input.picks[..i].contains(p));
        if input.picks.len() != q.correct.len()
            || !distinct
            || input
                .picks
                .iter()
                .any(|&p| usize::try_from(p).is_ok_and(|p| p >= limit) || p < 0)
        {
            return Err(INVALID);
        }
        let correct = q.correct == input.picks;
        let mut results = page.results.clone();
        results.push(correct);
        let done = results.len() == page.questions.len();
        let mut weak = self.record.weak.clone();
        if correct {
            if let Some(at) = weak.iter().position(|k| *k == q.kind) {
                weak.remove(at);
            }
        } else {
            weak.insert(0, q.kind.clone());
            let mut distinct: Vec<String> = Vec::new();
            for k in weak {
                if !distinct.contains(&k) {
                    distinct.push(k);
                }
            }
            distinct.truncate(6);
            weak = distinct;
        }
        let mut recent = self.record.recent.clone();
        if done {
            recent.insert(
                0,
                format!("{}/{}", results.iter().filter(|r| **r).count(), results.len()),
            );
            recent.truncate(8);
        }
        let next = StudyRecord {
            correct: self.record.correct + i32::from(correct),
            attempts: self.record.attempts + 1,
            complete: self.record.complete + i32::from(done),
            weak,
            recent,
            ..self.record.clone()
        };
        let updated = StudyPage {
            results,
            record: next.clone(),
            ..page.clone()
        };
        Ok(Answered {
            history: Self {
                record: next,
                active: (!done).then(|| updated.clone()),
                revision: self.revision + 1,
                last_session: if done {
                    page.session.clone()
                } else {
                    self.last_session.clone()
                },
            },
            page: updated,
        })
    }
}
