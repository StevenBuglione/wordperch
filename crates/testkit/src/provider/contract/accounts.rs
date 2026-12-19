use wordperch_core::utf16;

use super::super::declaration::{MODALITY_TASKS, TASKS};
use super::super::{AccountStatus, Disconnection, Execution, ModelSource, Problem, Steer};
use super::{
    A, B, Kit, after_cancel, connect, counted, device_code, failure, failure_text, first_task, format_request, named,
    per_reader, request, run_task, steers,
};
use crate::expected::Expected;

pub async fn the_declaration_is_complete_and_consistent(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    let declaration = subject.provider().declaration();
    assert_eq!(declaration.problems(), Vec::<String>::new());
    assert_eq!(
        declaration.account.per_reader(),
        subject.provider().accounts().is_some(),
        "reader accounts exactly when each reader has one"
    );
    assert_eq!(
        declaration.execution == Execution::Harness,
        declaration.recipe.is_some(),
        "a recipe exactly for a harness"
    );
    assert!(
        declaration.tasks.iter().all(|t| TASKS.contains(&t.task.as_str())),
        "a text provider declares reading tasks only"
    );
    if per_reader(subject) && !device_code(subject) {
        assert!(
            subject.good_code().is_some(),
            "a per-reader provider needs a stand-in sign-in"
        );
        assert!(subject.refused_code().is_some());
    }
    Ok(())
}

pub async fn every_steered_check_is_driven_or_waived(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    for (steer, reason) in subject.waived() {
        assert!(utf16::utf16_len(reason) >= 12, "waiving {steer:?} needs a reason");
    }
    for steer in Steer::ALL.into_iter().filter(|s| steers(&*subject, *s)) {
        let driven = kit.open().await;
        let drove = match steer {
            Steer::Count => driven.sent().is_some(),
            Steer::Ungrounded => driven.unground_next_answer(),
            Steer::Limited => driven.limit_upstream(),
            Steer::Interrupted => driven.interrupt_next_answer(),
            Steer::Revoked => driven.revoke(A),
        };
        assert!(
            drove,
            "the subject neither drives {steer:?} nor waives it with a reason"
        );
    }
    Ok(())
}

pub async fn an_undeclared_task_is_refused_before_anything_runs(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await?;
    let before = counted(subject);
    let declared = subject.provider().declaration().task_names();
    let undeclared = TASKS
        .iter()
        .chain(&MODALITY_TASKS)
        .filter(|t| !declared.iter().any(|d| d == *t));
    for task in undeclared {
        let refused = failure(&kit.watch, subject.provider().run(request(subject, A, task))).await?;
        assert_eq!(refused.problem, Problem::Unsupported, "{task}");
    }
    assert_eq!(before, counted(subject), "nothing was sent");
    Ok(())
}

pub async fn the_provider_is_branded_for_core_to_draw(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let declaration = subject.provider().declaration();
    let branding = declaration
        .branding
        .as_ref()
        .expected("declare the provider's branding")?;
    assert_eq!(branding.problems(declaration), Vec::<String>::new());
    assert!(
        branding.name(&declaration.label).starts_with(&declaration.label),
        "the provider's own name comes first"
    );
    Ok(())
}

pub async fn the_models_it_lists_are_ones_it_serves(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    let discovery = subject
        .provider()
        .declaration()
        .models
        .clone()
        .expected("declare where the models come from")?;
    connect(subject, A).await?;
    let declared = subject.provider().declaration().task_names();
    let before = counted(subject);
    let listed = subject.provider().models(A).await.expected("the models")?;
    assert_eq!(before, counted(subject), "listing models sends nothing");
    kit.watch.saw(&listed);
    for model in &listed {
        assert_eq!(model.problems(&declared), Vec::<String>::new(), "{}", model.id);
    }
    let ids: std::collections::BTreeSet<_> = listed.iter().map(|m| &m.id).collect();
    assert_eq!(listed.len(), ids.len(), "each model is listed once");
    match discovery.source {
        ModelSource::Default => assert!(listed.is_empty(), "a provider's own default lists no models"),
        ModelSource::Declared => assert_eq!(discovery.models, listed, "exactly the declared models"),
        ModelSource::Configured => assert_eq!(1, listed.len(), "exactly the model this server names"),
        ModelSource::Account => assert!(!listed.is_empty(), "a connected account lists its models"),
    }
    for model in listed.iter().take(3) {
        let runs = if model.tasks.is_empty() {
            declared.clone()
        } else {
            model.tasks.clone()
        };
        let Some(ask) = runs.iter().find_map(|t| format_request(subject, A, t, true)) else {
            continue;
        };
        run_task(&kit.watch, subject, named(&ask, &model.id)).await?;
        let others = declared.iter().filter(|t| !runs.contains(t));
        let Some(other) = others.into_iter().find_map(|t| format_request(subject, A, t, true)) else {
            continue;
        };
        let sent = counted(subject);
        let refused = failure(&kit.watch, subject.provider().run(named(&other, &model.id))).await?;
        assert_eq!(refused.problem, Problem::Unsupported, "{} {}", model.id, other.task);
        assert_eq!(sent, counted(subject), "a task the model doesn't run sends nothing");
    }
    Ok(())
}

pub async fn a_signed_out_reader_lists_no_account_models(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    let source = subject.provider().declaration().models.as_ref().map(|m| m.source);
    if source != Some(ModelSource::Account) {
        return Ok(());
    }
    let before = counted(subject);
    let refused = failure(&kit.watch, subject.provider().models(A)).await?;
    assert_eq!(refused.problem, Problem::SignedOut);
    assert_eq!(before, counted(subject));
    Ok(())
}

pub async fn a_model_the_provider_does_not_serve_is_refused_before_anything_runs(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    connect(subject, A).await?;
    let before = counted(subject);
    let other = named(&first_task(subject, A)?, "unknown/model-0");
    let refused = failure(&kit.watch, subject.provider().run(other)).await?;
    assert_eq!(refused.problem, Problem::Unsupported);
    assert_eq!(before, counted(subject), "nothing was sent");
    Ok(())
}

pub async fn a_signed_out_reader_runs_nothing(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    if !per_reader(subject) {
        return Ok(());
    }
    let before = counted(subject);
    let refused = failure(&kit.watch, subject.provider().run(request(subject, A, "explain"))).await?;
    assert_eq!(refused.problem, Problem::SignedOut);
    assert!(!failure_text(&refused).contains(subject.passage()));
    let accounts = subject.provider().accounts().expected("accounts")?;
    assert_eq!(accounts.status(A).await.expected("status")?, AccountStatus::SignedOut);
    assert_eq!(before, counted(subject), "nothing was sent");
    Ok(())
}

pub async fn each_reader_uses_only_their_own_account(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    if !per_reader(subject) {
        return Ok(());
    }
    let accounts = subject.provider().accounts().expected("accounts")?;
    connect(subject, A).await?;
    assert_eq!(accounts.status(B).await.expected("status")?, AccountStatus::SignedOut);
    run_task(&kit.watch, subject, request(subject, A, "explain")).await?;
    let refused = failure(&kit.watch, subject.provider().run(request(subject, B, "explain"))).await?;
    assert_eq!(refused.problem, Problem::SignedOut);
    connect(subject, B).await?;
    assert_eq!(
        accounts.disconnect(A).await.expected("disconnect")?,
        Disconnection::Removed
    );
    assert_eq!(accounts.status(A).await.expected("status")?, AccountStatus::SignedOut);
    assert_eq!(accounts.status(B).await.expected("status")?, AccountStatus::Connected);
    let refused = failure(&kit.watch, subject.provider().run(request(subject, A, "explain"))).await?;
    assert_eq!(refused.problem, Problem::SignedOut);
    assert_eq!(
        accounts.disconnect("reader-c").await.expected("disconnect")?,
        Disconnection::Removed
    );
    Ok(())
}

pub async fn a_revoked_account_runs_no_task(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    if !steers(subject, Steer::Revoked) {
        return Ok(());
    }
    connect(subject, A).await?;
    assert!(subject.revoke(A), "revoked");
    let tasks = subject.provider().declaration().task_names();
    for ask in tasks.iter().filter_map(|t| format_request(subject, A, t, true)) {
        let task = ask.task.clone();
        let refused = failure(&kit.watch, subject.provider().run(ask)).await?;
        assert_eq!(refused.problem, Problem::SignedOut, "{task}");
    }
    Ok(())
}

pub async fn a_second_line_or_refused_code_never_connects_and_is_never_repeated(kit: &mut Kit) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let subject = &*subject;
    if !per_reader(subject) {
        return Ok(());
    }
    let accounts = subject.provider().accounts().expected("accounts")?;
    if device_code(subject) {
        let sign_in = accounts.begin_sign_in(A).await.expected("a sign-in starts")?;
        let pasted = sign_in.prepare("pasted-text\nsecond-line").err().expected("refused")?;
        kit.watch.saw(&pasted);
        assert_eq!(pasted.problem, Problem::SignInCodeFormat);
        assert!(!pasted.detail.as_deref().unwrap_or_default().contains("pasted-text"));
        sign_in.cancel();
        subject.refuse_next_sign_in();
        let refused = after_cancel(|| accounts.begin_sign_in(A))
            .await
            .expected("a sign-in starts")?;
        let submitted = match refused.prepare("") {
            Ok(code) => refused.submit(code).await,
            Err(failure) => Err(failure),
        };
        let submitted = failure(&kit.watch, async { submitted }).await?;
        assert_eq!(submitted.problem, Problem::SignInFailed);
    } else {
        let sign_in = accounts.begin_sign_in(A).await.expected("a sign-in starts")?;
        let good = subject.good_code().expected("a code")?;
        let two_lines = sign_in
            .prepare(&format!("{good}\nsecond-line"))
            .err()
            .expected("refused")?;
        kit.watch.saw(&two_lines);
        assert_eq!(two_lines.problem, Problem::SignInCodeFormat);
        let refused_code = subject.refused_code().expected("a refused code")?;
        let submitted = match sign_in.prepare(&refused_code) {
            Ok(code) => sign_in.submit(code).await,
            Err(failure) => Err(failure),
        };
        let refused = failure(&kit.watch, async { submitted }).await?;
        assert_eq!(refused.problem, Problem::SignInFailed);
    }
    assert_eq!(accounts.status(A).await.expected("status")?, AccountStatus::SignedOut);
    Ok(())
}
