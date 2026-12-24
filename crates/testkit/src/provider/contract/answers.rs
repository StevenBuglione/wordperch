use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use wordperch_core::utf16;
use wordperch_intelligence_api::providers::task::check;

use super::super::declaration::TASKS;
use super::super::{Destination, Draft, Execution, Outcome, Problem, Steer, Subject, TaskRequest};
use super::{
    A, Kit, after_cancel, connect, counted, failure, failure_text, first_task, format_request, per_reader, plain,
    request, run_task, steers, study,
};
use crate::expected::Expected;

pub async fn an_explanation_cites_the_passage(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    if subject.provider().declaration().task("explain").is_none() {
        return Ok(());
    }
    connect(subject, A).await?;
    let outcome = run_task(&kit.watch, subject, request(subject, A, "explain")).await?;
    let Draft::Explanation { meaning, evidence } = outcome.result.draft else {
        anyhow::bail!("not an explanation")
    };
    assert!(
        !utf16::is_blank(&evidence) && subject.passage().contains(&evidence),
        "evidence is an exact substring of the passage"
    );
    assert!(!utf16::is_blank(&meaning));
    Ok(())
}

pub async fn each_declared_format_is_grounded_in_the_passage(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await?;
    for ask in format_requests(subject) {
        let draft = if ask.study.is_none() {
            run_task(&kit.watch, subject, ask.clone()).await?.result.draft
        } else {
            let before = counted(subject);
            let ran = subject.provider().run(ask.clone()).await;
            kit.watch.saw(&ran);
            match ran {
                Err(refused) if refused.problem == Problem::Unsupported => {
                    assert_eq!(before, counted(subject), "an unsupported study set sends nothing");
                    continue;
                }
                Err(failed) => anyhow::bail!("{} set failed: {failed}", ask.task),
                Ok(outcome) => outcome.result.draft,
            }
        };
        grounded_format(&ask, draft)?;
    }
    Ok(())
}

fn format_requests(subject: &dyn Subject) -> Vec<TaskRequest> {
    let declaration = subject.provider().declaration();
    let mut requests: Vec<TaskRequest> = declaration
        .tasks
        .iter()
        .filter_map(|t| format_request(subject, A, &t.task, false))
        .collect();
    if declaration.task("explain").is_some() {
        let mut lens = request(subject, A, "explain");
        lens.study = Some(study("explain", 2, Some("meaning"), None));
        requests.push(lens);
    }
    if declaration.task("ask").is_some_and(|t| t.prose) {
        let mut prose = request(subject, A, "ask");
        prose.question = Some("What happens here?".to_owned());
        prose.prose = true;
        requests.push(prose);
    }
    requests
}

fn grounded_format(ask: &TaskRequest, draft: Draft) -> anyhow::Result<()> {
    let label = format!("{}{}", ask.task, if ask.study.is_some() { " set" } else { "" });
    let grounded = check(ask, draft.clone()).map_err(|f| anyhow::anyhow!("{label} is ungrounded: {f}"))?;
    match (draft, grounded) {
        (
            Draft::Answer {
                title,
                because,
                citations,
                ..
            },
            Draft::Answer { citations: kept, .. },
        ) => {
            assert_eq!("ask", ask.task, "{label}");
            assert!(!utf16::is_blank(&title) && !utf16::is_blank(&because), "{label}");
            assert!(!citations.is_empty(), "{label} cites a passage");
            assert_eq!(citations.len(), kept.len(), "{label} cites only real passages");
        }
        (
            Draft::Entity {
                name,
                description,
                citations,
                ..
            },
            Draft::Entity { citations: kept, .. },
        ) => {
            assert_eq!("xray", ask.task, "{label}");
            assert!(!utf16::is_blank(&name) && !utf16::is_blank(&description), "{label}");
            assert!(!citations.is_empty(), "{label} cites a passage");
            assert_eq!(citations.len(), kept.len(), "{label} cites only real passages");
        }
        (Draft::Definition { definition, .. }, _) => {
            assert_eq!("word", ask.task, "{label}");
            assert!(!utf16::is_blank(&definition), "{label}");
        }
        (Draft::Prose { text, .. }, Draft::Prose { text: kept, .. }) => {
            assert!(ask.prose, "{label} answers in prose only when asked");
            assert!(!utf16::is_blank(&text), "{label}");
            assert_eq!(utf16::trim(&text), kept, "{label} cites only real passages");
        }
        (Draft::StudySet(items), Draft::StudySet(kept)) => {
            assert!(ask.study.is_some(), "{label}");
            assert!(
                !items.is_empty() && items.iter().all(|i| !utf16::is_blank(&i.point)),
                "{label}"
            );
            assert_eq!(items.len(), kept.len(), "{label} items name real passages");
            let quotes: Vec<&str> = items.iter().map(|i| utf16::trim(&i.quote)).collect();
            let kept: Vec<&str> = kept.iter().map(|i| i.quote.as_str()).collect();
            assert_eq!(quotes, kept, "{label} quotes come from the passage");
        }
        (other, _) => anyhow::bail!("{label} returned {other:?}"),
    }
    Ok(())
}

pub async fn an_ungrounded_answer_fails(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    if !steers(subject, Steer::Ungrounded) {
        return Ok(());
    }
    connect(subject, A).await?;
    let ask = first_task(subject, A)?;
    assert!(subject.unground_next_answer(), "ungrounded");
    let ran = subject.provider().run(ask.clone()).await;
    kit.watch.saw(&ran);
    let failed = match ran {
        Err(failure) => Some(failure),
        Ok(outcome) => check(&ask, outcome.result.draft).err(),
    };
    kit.watch.saw(&failed);
    assert_eq!(
        failed.map(|f| f.problem),
        Some(Problem::Failed),
        "the provider refuses an ungrounded draft, or returns one core's grounding check refuses"
    );
    Ok(())
}

pub async fn an_upstream_that_cannot_write_the_format_sends_nothing(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    if !steers(subject, Steer::Limited) {
        return Ok(());
    }
    connect(subject, A).await?;
    assert!(subject.limit_upstream(), "limited");
    let before = counted(subject);
    let refused = failure(&kit.watch, subject.provider().run(first_task(subject, A)?)).await?;
    assert!(
        matches!(refused.problem, Problem::Unsupported | Problem::Unavailable),
        "{:?}",
        refused.problem
    );
    assert_eq!(before, counted(subject), "nothing was sent");
    Ok(())
}

pub async fn an_interrupted_reply_is_never_retried(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    if !steers(subject, Steer::Interrupted) {
        return Ok(());
    }
    connect(subject, A).await?;
    let ask = first_task(subject, A)?;
    assert!(subject.interrupt_next_answer(), "interrupted");
    let before = counted(subject);
    let failed = failure(&kit.watch, subject.provider().run(ask.clone())).await?;
    assert!(
        matches!(
            failed.problem,
            Problem::OutcomeUnknown | Problem::Unavailable | Problem::Failed
        ),
        "{:?}",
        failed.problem
    );
    if let Some(before) = before {
        assert_eq!(Some(before + 1), counted(subject), "sent exactly once");
    }
    run_task(&kit.watch, subject, ask).await?;
    Ok(())
}

pub async fn usage_is_reported_for_the_receipt(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await?;
    let references = Arc::new(Mutex::new(Vec::<String>::new()));
    let first = first_task(subject, A)?;
    let mut ask = plain(&first);
    let kept = Arc::clone(&references);
    ask.on_reference = Arc::new(move |r| kept.lock().unwrap_or_else(PoisonError::into_inner).push(r.to_owned()));
    let outcome = run_task(&kit.watch, subject, ask).await?;
    let usage = &outcome.result.usage;
    let references = references.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert!(references.len() <= 1, "a reference is reported at most once");
    if let [reference] = references.as_slice() {
        assert_eq!(
            reference,
            usage.reference.as_ref().unwrap_or(reference),
            "the result names the reference core was given"
        );
        let recorded = subject
            .provider()
            .usage(A, reference)
            .await
            .expected("the provider's record")?;
        kit.watch.saw(&recorded);
        if let Some(recorded) = recorded {
            let named = recorded.reference.as_ref().unwrap_or(reference);
            assert_eq!(reference, named, "the record is for that request");
        }
    }
    if usage.cost.unwrap_or(0) > 0 {
        assert!(usage.currency.is_some(), "a cost has a currency");
    }
    let units = [usage.input_units, usage.output_units, usage.cost];
    assert!(units.into_iter().flatten().all(|n| n >= 0));
    destinations(subject, &outcome);
    Ok(())
}

fn destinations(subject: &dyn Subject, outcome: &Outcome) {
    let declaration = subject.provider().declaration();
    let configured = subject.configured_hosts();
    for host in &outcome.destinations {
        assert!(
            declaration.declares(host) || configured.contains(host),
            "{host} is a declared host"
        );
    }
    let remote = declaration.destination == Destination::Remote && declaration.execution == Execution::InProcess;
    if remote && subject.unreported_destinations().is_none() {
        assert!(!outcome.destinations.is_empty(), "a remote task names where it went");
    }
}

pub async fn the_readers_spend_bound_holds(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await?;
    let mut bounded = first_task(subject, A)?;
    bounded.max_cost = Some(1);
    let before = counted(subject);
    let ran = subject.provider().run(bounded).await;
    kit.watch.saw(&ran);
    match ran {
        Ok(outcome) => assert!(
            outcome.result.usage.cost.unwrap_or(0) <= 1,
            "the task cost no more than the bound"
        ),
        Err(refused) => {
            assert_eq!(refused.problem, Problem::Quota);
            assert_eq!(before, counted(subject), "nothing was sent");
        }
    }
    Ok(())
}

pub async fn cancelling_stops_the_task_and_leaves_the_provider_usable(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    connect(&*subject, A).await?;
    subject.stall_next_run();
    let running = Arc::clone(&subject);
    let ask = request(&*subject, A, "explain");
    let task = tokio::spawn(async move { running.provider().run(ask).await.map(|o| o.result.draft) });
    tokio::time::timeout(Duration::from_secs(30), async {
        while !subject.stalled() {
            assert!(
                !task.is_finished(),
                "the stalled task ended before it reached the stand-in"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expected("the task reached the stand-in")?;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!task.is_finished(), "the stalled task is still running");
    task.abort();
    let ended = tokio::time::timeout(Duration::from_secs(10), task)
        .await
        .expected("cancelled in time")?;
    assert!(ended.is_err_and(|e| e.is_cancelled()), "cancelled");
    let again = after_cancel(|| subject.provider().run(request(&*subject, A, "explain"))).await;
    kit.watch.saw(&again);
    again.map_err(|f| anyhow::anyhow!("explain failed after the cancel: {f}"))?;
    Ok(())
}

pub async fn failures_carry_no_text_or_secret(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    let mut failures = Vec::new();
    if per_reader(subject) {
        failures.push(failure(&kit.watch, subject.provider().run(request(subject, A, "explain"))).await?);
    }
    connect(subject, A).await?;
    let declared = subject.provider().declaration().task_names();
    if let Some(task) = TASKS.iter().find(|t| !declared.iter().any(|d| d == *t)) {
        failures.push(failure(&kit.watch, subject.provider().run(request(subject, A, task))).await?);
    }
    if steers(subject, Steer::Ungrounded) {
        assert!(subject.unground_next_answer(), "ungrounded");
        let ran = subject.provider().run(first_task(subject, A)?).await;
        kit.watch.saw(&ran);
        if let Err(failed) = ran {
            failures.push(failed);
        }
    }
    for failed in failures {
        assert!(
            !failure_text(&failed).contains(subject.passage()),
            "a failure repeats no passage"
        );
    }
    Ok(())
}
