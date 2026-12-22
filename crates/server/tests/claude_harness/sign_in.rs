use crate::*;

#[test]
fn codes_addresses_and_transcripts_never_carry_a_secret() {
    assert!(claude::valid_code(&code()));
    assert!(!claude::valid_code("short"));
    assert!(!claude::valid_code("has a space in it"));
    assert_eq!(
        claude::clean_code(&format!(" \u{1b}[200~{}\u{1b}[201~\n", code())),
        code()
    );
    let described = claude::describe_code("ab\u{3}cd é f");
    assert_eq!(
        described,
        "9 characters, control characters, perhaps from Ctrl+V in a terminal, spaces, non-ASCII characters"
    );
    assert!(claude::valid_authorize_url(URL));
    for bad in [
        "https://claude.ai/oauth/authorize?",
        "https://claude.ai:443/oauth/authorize?x=1",
        "https://user@claude.ai/oauth/authorize?x=1",
        "https://claude.ai.example/oauth/authorize?x=1",
        "http://claude.ai/oauth/authorize?x=1",
        "https://claude.ai/oauth/authorize?x=1#f",
        "https://claude.ai/oauth/authorize?x=<1>",
        "https://claude.ai/oauth/authorize?x=%zz",
    ] {
        assert!(!claude::valid_authorize_url(bad), "{bad}");
    }
    let redacted = claude::redact(&format!("\u{1b}[31mOpen {URL} then paste {}\u{1b}[0m", code()));
    assert_eq!(redacted, "Open … then paste …");
    assert!(!redacted.contains("5eedc0de"));
}

#[test]
fn only_a_claude_sign_in_for_the_same_account_is_written_back() {
    let good = credentials(&secret("access"));
    assert!(claude::expected(&good));
    let renewed = json!({"organizationUuid": "o", "claudeAiOauth": {
        "accessToken": "a", "refreshToken": "r", "expiresAt": 1, "refreshTokenExpiresAt": 2, "scopes": ["user:inference"],
        "subscriptionType": "max", "subscriptionTypeSource": "profile", "subscriptionTypeVerifiedAt": 3,
        "rateLimitTier": null, "clientId": "c", "accountUuid": "u", "addedLater": {"any": true}
    }});
    assert!(claude::expected(&renewed.to_string()));
    assert!(!claude::expected(
        r#"{"claudeAiOauth": {"accessToken": "a", "refreshToken": "r"}}"#
    ));
    assert!(!claude::expected(
        &json!({"claudeAiOauth": {"accessToken": "a", "refreshToken": "r", "expiresAt": "soon"}}).to_string()
    ));
    assert!(!claude::expected(
        &json!({"claudeAiOauth": {"accessToken": "a", "refreshToken": "r", "expiresAt": 1, "apiKey": "x"}}).to_string()
    ));
    assert!(!claude::expected(&json!({"claudeAiOauth": {}, "other": 1}).to_string()));
    let report = |from: &str, account: &str, copy: &str, credentials: &str| {
        let body = json!({"from": from, "credentials": credentials, "account": account, "copyAccount": copy});
        CredentialsReport::parse(&base64::engine::general_purpose::STANDARD_NO_PAD.encode(body.to_string())).unwrap()
    };
    let sha = "ab".repeat(32);
    assert_eq!(report(&sha, "acct", "acct", &good).problem(), None);
    assert_eq!(
        report("", "acct", "acct", &good).problem(),
        Some("The run started without a sign-in")
    );
    assert_eq!(
        report(&sha, "acct", "other", &good).problem(),
        Some("The refreshed sign-in belongs to another account")
    );
    assert_eq!(
        report(&sha, "acct", "acct", "{}").problem(),
        Some("The refreshed sign-in is not in the expected shape")
    );
    assert_eq!(
        format!("{:?}", report(&sha, "acct", "acct", &good)),
        "CredentialsReport(redacted)"
    );
    assert!(CredentialsReport::parse("%%%").is_none());
}

#[tokio::test]
async fn status_reads_only_the_account_category() {
    let world = world().await;
    let provider = world.provider();
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::SignedOut));
    assert!(
        world.claude_runs().is_empty(),
        "nothing runs for a reader without a volume"
    );
    world.volume("ann").await;
    world.status(true, "claude.ai");
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::Connected));
    world.status(true, "console");
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::OtherAccount));
    world.status(false, "none");
    assert_eq!(provider.status("ann").await, Ok(AccountStatus::SignedOut));
    let run = &world.claude_runs()[0];
    assert_eq!(run["Entrypoint"], json!([claude::LAUNCH, "run"]));
    assert_eq!(run["Cmd"], json!(["auth", "status", "--json"]));
    assert!(run["Env"].to_string().contains(claude::NONCE));
    assert_eq!(run["HostConfig"]["Mounts"][0]["ReadOnly"], true);
    assert!(!world.created().contains("reader@example.invalid"));
    let kinds: Vec<_> = world.ledger().into_iter().map(|(k, o, _)| (k, o)).collect();
    assert!(kinds.iter().all(|(k, _)| k == "status"), "{kinds:?}");
}

fn login(stderr: &str, exit: i64) -> Transcript {
    Transcript::new(exit)
        .stdout("Opening browser to sign in…\n")
        .stdout(&format!("If the browser didn't open, visit: {URL}\n"))
        .stdout("Paste code here if prompted > ")
        .input()
        .stderr(stderr)
}

#[tokio::test]
async fn a_pasted_code_reaches_only_claudes_own_login() {
    let world = world().await;
    let readers = ReaderProviders::new(Arc::new(world.provider()));
    world.engine.queue(&world.image, login("", 0));
    world.status(true, "claude.ai");
    let pending = readers.begin("ann", Surface::Phone).await.unwrap();
    assert_eq!(pending.authorize_url, URL);
    assert_eq!(pending.domain, "claude.ai");
    let misshapen = readers.complete("ann", Surface::Phone, &pending.id, "ab cd").await;
    assert_eq!(misshapen.unwrap_err().to_string(), "claude_sign_in_code_format");
    let pasted = format!("  {}\n", code());
    let connected = readers.complete("ann", Surface::Phone, &pending.id, &pasted).await;
    assert_eq!(connected.unwrap(), AccountStatus::Connected);
    let inputs = world.engine.inputs();
    assert_eq!(inputs[0].command, ["auth", "login", "--claudeai"]);
    assert_eq!(inputs[0].bytes, format!("{}\n", code()).into_bytes());
    let login = &world.claude_runs()[0];
    assert_eq!(login["Entrypoint"], json!([claude::BINARY]));
    assert_eq!(login["HostConfig"]["Mounts"][0]["ReadOnly"], false);
    assert!(
        !world.created().contains(&code()),
        "the code goes only to standard input"
    );
    let ledger = format!("{:?}", world.ledger());
    assert!(ledger.contains("sign_in") && !ledger.contains("5eedc0de"));
    let used = readers.complete("ann", Surface::Phone, &pending.id, &code()).await;
    assert_eq!(used.unwrap_err().to_string(), "claude_sign_in_invalid");
}

#[tokio::test]
async fn a_refused_sign_in_says_why_without_the_code() {
    let world = world().await;
    let provider = world.provider();
    let said = format!("Error: invalid code {}\n", code());
    world.engine.queue(&world.image, login(&said, 1));
    let sign_in = provider.begin_sign_in("ann").await.unwrap();
    let code = sign_in.prepare(&code()).unwrap();
    let refused = sign_in.submit(code.clone()).await.unwrap_err();
    assert_eq!(refused.problem, Problem::SignInFailed);
    let detail = refused.detail.unwrap();
    assert!(detail.starts_with("Claude exited with code 1"), "{detail}");
    assert!(detail.contains(" / Error: invalid code …"), "{detail}");
    assert!(!detail.contains(&code) && !detail.contains("5eedc0de"));
    world.engine.queue(
        &world.image,
        Transcript::new(1).stderr("Error: no TTY and no browser\n"),
    );
    let quiet = provider.begin_sign_in("ann").await.err().unwrap();
    assert_eq!(quiet.problem, Problem::SignInFailed);
    assert_eq!(
        quiet.detail.as_deref(),
        Some("Claude printed no claude.ai sign-in address within 5 s. Claude said: Error: no TTY and no browser")
    );
}

fn report(from: &str, account: &str, copy: &str, access: &str) -> String {
    let body = json!({"from": from, "credentials": credentials(access), "account": account, "copyAccount": copy});
    format!(
        "wordperch-result 5eedc000nonce {}\n",
        base64::engine::general_purpose::STANDARD.encode(body.to_string())
    )
}

#[tokio::test]
async fn a_refreshed_sign_in_is_written_back_only_by_the_rules() {
    let world = world().await;
    let volume = world.volume("ann").await;
    let containers = ClaudeContainers::new(
        world.runtime.clone(),
        &world.image,
        &world.prepare,
        Arc::clone(&world.hosting.proxy),
        Some(Arc::clone(&world.runs)),
    )
    .unwrap()
    .fixed_nonce("5eedc000nonce");
    let program = Program {
        containers,
        version: VERSION.into(),
        sha256: program_sha(),
        volume,
        harness: world.hosting.harness(claude::PROVIDER).await.unwrap(),
        runs: Some(Arc::clone(&world.runs)),
    };
    let from = "ab".repeat(32);
    let access = secret("access");
    let status = json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"}).to_string();
    let scripted = |stderr: &str| Transcript::new(0).stdout(&status).stderr("warming up\n").stderr(stderr);
    for (stored, outcome) in [(0, "completed"), (3, "discarded"), (1, "failed")] {
        world
            .engine
            .queue(&world.image, scripted(&report(&from, "acct", "acct", &access)));
        world.engine.queue(&world.image, Transcript::new(stored).input());
        assert_eq!(claude::status(&program, &quick()).await, Ok(AccountState::Connected));
        assert_eq!(world.ledger()[0].0, "credentials");
        assert_eq!(world.ledger()[0].1, outcome);
    }
    let store = world.engine.inputs().last().cloned().unwrap();
    assert_eq!(store.command, ["store", from.as_str()]);
    assert_eq!(
        store.bytes,
        credentials(&access).into_bytes(),
        "the sign-in goes only to standard input"
    );
    world
        .engine
        .queue(&world.image, scripted(&report(&from, "acct", "other", &access)));
    assert_eq!(claude::status(&program, &quick()).await, Ok(AccountState::Connected));
    assert_eq!(
        world.ledger()[0],
        (
            "credentials".to_owned(),
            "refused".to_owned(),
            Some("The refreshed sign-in belongs to another account".to_owned())
        )
    );
    let stores = world
        .claude_runs()
        .into_iter()
        .filter(|c| c["Cmd"][0] == "store")
        .count();
    assert_eq!(stores, 3, "a refused report never reaches the volume");
    assert!(!world.created().contains(&access));
    assert!(!format!("{:?}", world.ledger()).contains(&access));
}

#[tokio::test]
async fn sign_out_removes_the_volume_only_when_claude_confirms() {
    let world = world().await;
    let provider = world.provider();
    assert_eq!(provider.disconnect("ann").await, Ok(Disconnection::Removed));
    world.volume("ann").await;
    world.engine.queue(&world.image, Transcript::new(0));
    world.status(true, "claude.ai");
    assert_eq!(provider.disconnect("ann").await, Ok(Disconnection::Unconfirmed));
    assert_eq!(
        world.engine.volumes().len(),
        1,
        "an unconfirmed sign-out keeps the volume"
    );
    world.engine.queue(&world.image, Transcript::new(0));
    world.status(false, "none");
    assert_eq!(provider.disconnect("ann").await, Ok(Disconnection::Removed));
    assert_eq!(world.engine.volumes(), Vec::<String>::new());
    let logout = world
        .claude_runs()
        .into_iter()
        .find(|c| c["Cmd"] == json!(["auth", "logout"]))
        .unwrap();
    assert_eq!(logout["Entrypoint"], json!([claude::BINARY]));
}
