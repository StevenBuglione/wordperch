use std::sync::Arc;
use std::time::Duration;

use super::super::Problem;
use super::super::declaration::{CONVERSATION, modality_io};
use super::{A, Kind, Kit, Subject, failure, failure_text, sorted};
use crate::expected::Expected;

pub async fn the_declaration_is_one_task_with_exactly_its_modalities<K: Kind>(kit: &mut Kit<K>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let provider = K::provider(&subject);
    let declaration = provider.declaration();
    assert_eq!(declaration.problems(), Vec::<String>::new());
    assert_eq!(declaration.task_names(), vec![K::TASK.to_owned()], "one modality task");
    let declared = declaration.tasks.first().expected("one modality task")?;
    let (input, output) = modality_io(K::TASK).expected("a modality task")?;
    assert_eq!((input, output), (sorted(&declared.input), sorted(&declared.output)));
    assert_eq!(declared.live, K::TASK == CONVERSATION, "only the conversation is live");
    assert_eq!(
        declaration.account.per_reader(),
        provider.accounts().is_some(),
        "reader accounts exactly when each reader has one"
    );
    assert!(
        declaration.branding.is_some() && declaration.models.is_some(),
        "declare branding and where models come from"
    );
    subject.connect(A);
    let listed = provider.models(A).await.expected("the models")?;
    for model in listed {
        assert_eq!(
            model.problems(&declaration.task_names()),
            Vec::<String>::new(),
            "{}",
            model.id
        );
    }
    Ok(())
}

pub async fn what_the_provider_does_not_support_is_refused_before_anything_is_sent<K: Kind>(
    kit: &mut Kit<K>,
) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let before = subject.sent();
    for (why, request) in K::unsupported(&subject, A) {
        assert_eq!(
            failure(&kit.watch, request).await?.problem,
            Problem::Unsupported,
            "{why}"
        );
        assert_eq!(before, subject.sent(), "{why} sends nothing");
    }
    Ok(())
}

pub async fn a_signed_out_reader_sends_nothing<K: Kind>(kit: &mut Kit<K>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    if !K::provider(&subject).declaration().account.per_reader() {
        return Ok(());
    }
    let before = subject.sent();
    let refused = failure(&kit.watch, K::supported(&subject, A, None)).await?;
    assert_eq!(refused.problem, Problem::SignedOut);
    assert_eq!(before, subject.sent());
    Ok(())
}

pub async fn usage_names_only_declared_hosts<K: Kind>(kit: &mut Kit<K>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let receipt = kit.supported(&subject, None).await.expected("supported")?;
    if receipt.usage.cost.unwrap_or(0) > 0 {
        assert!(receipt.usage.currency.is_some(), "a cost has a currency");
    }
    let declaration = K::provider(&subject).declaration();
    let configured = subject.configured_hosts();
    for host in &receipt.destinations {
        assert!(
            declaration.declares(host) || configured.contains(host),
            "{host} is declared"
        );
    }
    Ok(())
}

pub async fn the_readers_spend_bound_holds<K: Kind>(kit: &mut Kit<K>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let before = subject.sent();
    match kit.supported(&subject, Some(1)).await {
        Ok(receipt) => assert!(
            receipt.usage.cost.unwrap_or(0) <= 1,
            "the request cost no more than the bound"
        ),
        Err(refused) => {
            assert_eq!(refused.problem, Problem::Quota);
            assert_eq!(before, subject.sent(), "nothing was sent");
        }
    }
    Ok(())
}

pub async fn cancelling_stops_the_request_and_leaves_the_provider_usable<K: Kind>(
    kit: &mut Kit<K>,
) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    subject.stall_next();
    let running = Arc::clone(&subject);
    let request = tokio::spawn(async move { K::supported(&*running, A, None).await.map(|s| s.receipt) });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!request.is_finished(), "the stalled request is still running");
    request.abort();
    let ended = tokio::time::timeout(Duration::from_secs(10), request)
        .await
        .expected("cancelled in time")?;
    assert!(ended.is_err_and(|e| e.is_cancelled()), "cancelled");
    kit.supported(&subject, None).await.expected("usable again")?;
    Ok(())
}

pub async fn failures_carry_no_text<K: Kind>(kit: &mut Kit<K>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let mut text = String::new();
    for (_, request) in K::unsupported(&subject, A) {
        text.push_str(&failure_text(&failure(&kit.watch, request).await?));
        text.push(' ');
    }
    for private in K::private_text(&subject) {
        assert!(!text.contains(&private), "a failure repeats no text");
    }
    Ok(())
}
