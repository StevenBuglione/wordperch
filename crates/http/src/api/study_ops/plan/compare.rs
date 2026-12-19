use super::super::{Stop, stale};
use wordperch_intelligence::rules::study::{StudyRequest, StudySource};
use wordperch_intelligence::study::operations::Ticket;
use wordperch_store::now;

pub(super) fn compares_with(
    original: &Ticket,
    input: &StudyRequest,
    sources: &[StudySource],
    up_to: Option<i32>,
    edition: &str,
) -> Result<(), Stop> {
    let prior = original.completed(now())?;
    if !prior.blocks.iter().any(|b| b.ai)
        || prior.sources != sources
        || prior.up_to != up_to
        || original.edition != edition
        || sources.is_empty()
        || wordperch_intelligence::rules::study::source_only_question(input, sources).is_some()
    {
        return Err(stale());
    }
    Ok(())
}
