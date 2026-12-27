use crate::*;

#[tokio::test]
async fn a_device_sign_in_connects_the_reader() {
    let world = world().await;
    let provider = world.provider(quick());
    world.engine.queue(&world.image, login("WXYZ-5EED"));
    world.engine.file(AUTH_FILE, &auth("acct-1", 1));
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    assert_eq!(sign_in.authorize_url(), "https://auth.openai.com/codex/device");
    assert_eq!(sign_in.domain(), "auth.openai.com");
    assert_eq!(sign_in.user_code(), Some("WXYZ-5EED"));
    assert_eq!(sign_in.prepare("ABC").unwrap_err().problem, Problem::SignInCodeFormat);
    assert_eq!(
        sign_in.submit(sign_in.prepare(" ").unwrap()).await,
        Ok(AccountStatus::Connected)
    );
    assert_eq!(sign_in.finished(), Some(true));
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::Connected));
    assert_eq!(provider.status("bob").await, Ok(AccountStatus::SignedOut));
    assert_eq!(world.stored().await, compact(&auth("acct-1", 1)).unwrap());
    let created = world.engine.created();
    let login = created.iter().find(|c| c["Cmd"][0] == "login").unwrap();
    assert_eq!(login["Entrypoint"], json!([codex::BINARY]));
    assert_eq!(login["Cmd"], json!(codex::login_arguments()));
    assert!(login["Env"].to_string().contains("CODEX_HOME=/profile"));
    eventually(|| world.engine.volumes().is_empty()).await;
}

#[tokio::test]
async fn a_waiting_sign_in_holds_the_readers_step_until_cancelled() {
    let world = world().await;
    let provider = world.provider(quick());
    world.engine.queue(&world.image, login("WXYZ-5EED").held());
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    assert_eq!(sign_in.finished(), None);
    let busy = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(busy.problem, Problem::Unavailable);
    assert_eq!(
        provider.run(explain("ann")).await.unwrap_err().problem,
        Problem::SignedOut
    );
    sign_in.cancel();
    assert_eq!(sign_in.finished(), Some(false));
    assert_eq!(
        sign_in.submit(String::new()).await.unwrap_err().problem,
        Problem::Cancelled
    );
    eventually(|| world.engine.containers() == 0 && world.engine.volumes().is_empty()).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    world.engine.queue(&world.image, login("WXYZ-5EED").held());
    let again = provider.begin_sign_in("ann").await.unwrap();
    again.cancel();
}

#[tokio::test]
async fn a_workspace_without_device_codes_says_where_to_turn_them_on() {
    let world = world().await;
    let provider = world.provider(quick());
    let off = Transcript::new(1).stderr("Error: device code login is not enabled for this workspace\n");
    world.engine.queue(&world.image, off);
    let refused = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(refused, Failure::with(Problem::SignInSetting, codex::SETTING_OFF));
    world
        .engine
        .queue(&world.image, Transcript::new(2).stdout("nothing useful\n"));
    let failed = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(
        failed,
        Failure::with(Problem::SignInFailed, "ChatGPT showed no device sign-in (exit 2)")
    );
    world.engine.queue(&world.image, login("WXYZ-5EED"));
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    let left_nothing = sign_in.submit(String::new()).await.unwrap_err();
    assert_eq!(
        left_nothing,
        Failure::with(Problem::SignInFailed, "ChatGPT left no sign-in")
    );
}

#[tokio::test]
async fn a_refreshed_sign_in_is_written_back_only_for_the_same_account() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    let run = |world: &World| {
        world
            .engine
            .queue(&world.image, Transcript::new(0).stdout(&events(&grounded())));
    };
    run(&world);
    world.engine.file(AUTH_FILE, &auth("acct-1", 2));
    provider.run(explain("ann")).await.unwrap();
    assert_eq!(world.stored().await, compact(&auth("acct-1", 2)).unwrap());
    run(&world);
    world.engine.file(AUTH_FILE, &auth("acct-other", 3));
    provider.run(explain("ann")).await.unwrap();
    assert_eq!(world.stored().await, compact(&auth("acct-1", 2)).unwrap());
    run(&world);
    world.engine.file(AUTH_FILE, br#"{"OPENAI_API_KEY": "k"}"#);
    provider.run(explain("ann")).await.unwrap();
    assert_eq!(world.credentials(), ["refused", "refused", "completed"]);
    let kept = world.runs.last("codex").into_iter();
    let reasons: Vec<Option<String>> = kept.filter(|r| r.kind == "credentials").map(|r| r.reason).collect();
    assert_eq!(
        reasons[..2],
        [
            Some("Not a ChatGPT sign-in".into()),
            Some("Another ChatGPT account".into())
        ]
    );
}

#[tokio::test]
async fn a_sign_in_since_the_run_began_wins_and_one_step_runs_at_a_time() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(Times {
        run: Duration::from_millis(800),
        ..quick()
    });
    world.engine.queue(&world.image, Transcript::new(0).held());
    world.engine.file(AUTH_FILE, &auth("acct-1", 2));
    let running = tokio::spawn({
        let provider = provider.clone();
        async move { provider.run(explain("ann")).await }
    });
    eventually(|| world.engine.containers() > 0 && world.engine.created().iter().any(|c| c["Cmd"][0] == "exec")).await;
    let busy = provider.run(explain("ann")).await.unwrap_err();
    assert_eq!(
        busy,
        Failure::with(Problem::Unavailable, "another ChatGPT step is running for this reader")
    );
    world.link(&auth("acct-1", 9)).await;
    let late = running.await.unwrap().unwrap_err();
    assert_eq!(
        late,
        Failure::with(Problem::Unavailable, "ChatGPT did not answer within 0 seconds")
    );
    assert_eq!(world.stored().await, compact(&auth("acct-1", 9)).unwrap());
    assert_eq!(world.credentials(), ["discarded"]);
    eventually(|| world.engine.containers() == 0 && world.engine.volumes().is_empty()).await;
}

#[tokio::test]
async fn a_refused_sign_in_asks_the_reader_to_sign_in_again() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    let refused = json!({"type": "turn.failed", "error": {"message": "401 Unauthorized"}}).to_string();
    world
        .engine
        .queue(&world.image, Transcript::new(1).stdout(&format!("{refused}\n")));
    let failed = provider.run(explain("ann")).await.unwrap_err();
    assert_eq!(
        failed,
        Failure::with(Problem::SignedOut, "ChatGPT reported the sign-in was refused")
    );
    assert_eq!(world.vault.state("ann").await.as_deref(), Some("needs_relink"));
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::SignedOut));
}

#[tokio::test]
async fn disconnect_removes_the_vault_copy() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    assert_eq!(provider.disconnect("ann").await, Ok(Disconnection::Removed));
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::SignedOut));
    assert_eq!(world.vault.state("ann").await, None);
    let audit: Vec<String> = world
        .store
        .read(|db| {
            let mut statement = db.prepare("SELECT action||':'||actor FROM credential_audit ORDER BY id")?;
            let rows = statement.query_map([], |r| r.get(0))?;
            Ok::<_, wordperch_store::Error>(rows.collect::<rusqlite::Result<Vec<String>>>()?)
        })
        .unwrap();
    assert_eq!(audit, ["linked:reader", "removed:reader"]);
}
