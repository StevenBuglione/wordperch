use super::super::{Stop, stale};
use crate::hosts::Ticket;
use wordperch_intelligence_api::rules::study::StudyRequest;
use wordperch_intelligence_api::rules::study::StudySource;
use wordperch_intelligence_api::study::operations::Ticket as _;
use wordperch_store::now;

use crate::Services;

pub(super) fn compares_with<S: Services>(
    original: &Ticket<S>,
    input: &StudyRequest,
    sources: &[StudySource],
    up_to: Option<i32>,
    edition: &str,
) -> Result<(), Stop> {
    let prior = original.completed(now())?;
    if !prior.blocks.iter().any(|b| b.ai)
        || prior.sources != sources
        || prior.up_to != up_to
        || original.edition() != edition
        || sources.is_empty()
        || wordperch_intelligence_api::rules::study::source_only_question(input, sources).is_some()
    {
        return Err(stale());
    }
    Ok(())
}
