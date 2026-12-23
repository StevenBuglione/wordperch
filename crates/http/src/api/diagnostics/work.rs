use std::time::{Duration, Instant};

use wordperch_signals::event::{Job, Outcome};
use wordperch_signals::{Label, Trace, current, metric};

const ROUND: Duration = Duration::from_secs(10);

pub(in crate::api) async fn job<T, E>(
    name: &'static str,
    work: impl Future<Output = Result<T, E>>,
    reason: impl FnOnce(&E) -> Option<&'static str>,
) -> Result<T, E> {
    let trace = current().map_or_else(Trace::fresh, |trace| trace.child());
    let started = Instant::now();
    trace
        .scope(async {
            let result = work.await;
            wordperch_signals::send(Job {
                job: Label::new(name),
                outcome: Outcome::from_ok(result.is_ok()),
                reason: result.as_ref().err().and_then(reason).map(Label::new),
                took: started.elapsed(),
            });
            result
        })
        .await
}

pub(in crate::api) async fn round<T, E>(name: &'static str, work: impl Future<Output = Result<T, E>>) -> Result<T, E> {
    let started = Instant::now();
    let result = Trace::fresh().scope(work).await;
    let took = started.elapsed();
    let outcome = Outcome::from_ok(result.is_ok());
    if result.is_err() || took >= ROUND {
        wordperch_signals::send(Job {
            job: Label::new(name),
            outcome,
            reason: None,
            took,
        });
    } else {
        metric::observe("wordperch.job.duration", Label::new(name), outcome, took);
    }
    result
}
