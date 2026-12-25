use serde::{Deserialize, Serialize};

use super::{Cited, Line, Spot, Texts, Told};
use crate::rules::numbers::Numbers;
use crate::rules::scope::Scope;

pub(super) const QUESTION: usize = 110;
pub(super) const POINT: usize = 90;
pub(super) const MOST_POINTS: usize = 4;
pub(super) const LEAST_POINTS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask<P> {
    pub text: String,
    pub points: Vec<Line<P>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<P> {
    #[serde(flatten)]
    pub told: Told<P>,
    #[serde(default = "Option::default", skip_serializing_if = "Option::is_none")]
    pub ask: Option<Ask<P>>,
}

impl Ask<Spot> {
    pub fn spots(&self) -> impl Iterator<Item = &Spot> {
        self.points.iter().flat_map(|point| &point.from)
    }

    pub fn within(&self, limit: &Scope) -> bool {
        self.points
            .iter()
            .all(|point| !point.from.is_empty() && point.from.iter().all(|spot| spot.within(limit)))
    }

    pub fn cited(&self, texts: &Texts) -> Option<Ask<Cited>> {
        Some(Ask {
            text: self.text.clone(),
            points: self
                .points
                .iter()
                .map(|point| point.cited(texts))
                .collect::<Option<_>>()?,
        })
    }
}

impl Ask<Cited> {
    #[must_use]
    pub fn numbered(mut self, numbers: &Numbers<'_>) -> Self {
        for from in self.points.iter_mut().flat_map(|point| &mut point.from) {
            numbers.put(&mut from.spot);
        }
        self
    }
}
