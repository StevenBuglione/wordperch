use super::*;

const VOICE: &str = "Cleo";

fn named<'a>(list: &'a Value, field: &str, id: &str) -> &'a Value {
    let mut listed = list.as_array().unwrap().iter();
    listed.find(|one| one[field] == id).unwrap()
}

impl Brought {
    async fn as_ann(&self, cookies: &str, verb: &str, path: &str, body: Value) -> Value {
        let (status, answer) = send(&self.world.server, verb, path, cookies, body).await;
        assert!((200..300).contains(&status), "{verb} {path}: {status} {answer}");
        answer
    }

    async fn asks(&self, cookies: &str, path: &str) -> Value {
        self.as_ann(cookies, "GET", path, Value::Null).await
    }

    async fn talking(&self) -> (String, String) {
        let reader = self.world.reader("ann").await;
        let cookies = format!("{}; {reader}", self.world.home.owner);
        let ann: String = self
            .world
            .home
            .db
            .query_row("SELECT id FROM library_reader WHERE name='ann'", [], |row| row.get(0))
            .unwrap();
        let runtime = self.world.host.runtime.as_ref().unwrap();
        let volume = runtime.volume_name(&self.program, &ann).unwrap();
        self.world.engine.keep_volume(&volume);

        let account = self.asks(&cookies, "me/ai").await;
        let account = named(&account["connections"], "provider", &self.program);
        let agreed = json!({"version": account["disclosure"]["version"], "adult": true});
        let path = format!("me/ai/{}", self.program);
        self.as_ann(&cookies, "POST", &format!("{path}/agreement"), agreed)
            .await;

        let voices = self.asks(&cookies, "admin/voice").await;
        let voice = named(&voices["ownerVoices"], "id", &self.program);
        assert_eq!(voice["on"], false);
        let agents = self.asks(&cookies, "me/voice/agents").await;
        assert_eq!(named(&agents["agents"], "id", &self.program)["problem"], "off");
        let accounts = Box::pin(crate::api::ai_accounts::accounts(&self.world.server)).await;
        let accounts = accounts.unwrap_or_else(|_| panic!("the accounts are ready"));
        let shown = voice["version"].as_str().unwrap();
        accounts.allow_owner_voice(&self.program, &ann, shown).unwrap();
        let account = self.asks(&cookies, "me/ai").await;
        let question = &named(&account["connections"], "provider", &self.program)["question"];
        let answer = json!({"version": question["version"], "choice": false});
        self.as_ann(&cookies, "POST", &format!("{path}/answer"), answer).await;
        let destination = &named(&agents["agents"], "id", &self.program)["destination"];
        let chosen =
            json!({"allowed": true, "saves": true, "chosen": true, "voice": VOICE, "destination": destination});
        let agent = format!("me/voice/agents/{}", self.program);
        self.as_ann(&cookies, "PUT", &agent, chosen).await;
        (cookies, volume)
    }

    async fn hers(&self, cookies: &str) -> [Value; 3] {
        let (accounts, agents, voices) = (
            self.asks(cookies, "me/ai").await,
            self.asks(cookies, "me/voice/agents").await,
            self.asks(cookies, "admin/voice").await,
        );
        let voice = named(&voices["ownerVoices"], "id", &self.program);
        assert_eq!(voice["on"], true, "{voice}");
        let agent = named(&agents["agents"], "id", &self.program);
        assert_eq!(
            agent["problem"], "unavailable",
            "nothing she agreed to is missing; this engine only has no network: {agent}"
        );
        assert_eq!(
            (&agents["chosen"], &agent["voice"]),
            (&json!(self.program), &json!(VOICE))
        );
        let account = named(&accounts["connections"], "provider", &self.program);
        assert_eq!(account["disclosure"]["agreed"], true, "{account}");
        assert_eq!(account["question"]["state"], "given", "{account}");
        [account.clone(), agent.clone(), voice.clone()]
    }

    fn installation(&self) -> (String, String, bool) {
        let kept = "SELECT granted_json,json_remove(settings_json,'$.providerDigest'),enabled
             FROM plugin_installation WHERE id=?";
        let read = |row: &rusqlite::Row<'_>| Ok((row.get(0)?, row.get(1)?, row.get(2)?));
        self.world.home.db.query_row(kept, [ANTIGRAVITY], read).unwrap()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_update_that_came_with_the_server_keeps_the_sign_in_the_permission_and_the_voice() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    let (ann, volume) = Box::pin(brought.talking()).await;
    let (hers, installation) = (brought.hers(&ann).await, brought.installation());
    let row = brought.row().await;
    assert_eq!(
        (&row["from"], &row["to"], &row["asks"]),
        (&json!(OLDER), &newest(), &json!([])),
        "one press is enough: {row}"
    );

    brought.press().await;
    let done = brought.settled().await;
    assert!(brought.answers().await, "{done}");
    assert_eq!(brought.page().await["installed"], newest());
    assert_eq!(brought.hers(&ann).await, hers);
    assert_eq!(brought.installation(), installation);
    assert!(brought.world.engine.has_volume(&volume), "she is still signed in");

    brought.world.ok("POST", &format!("{PATH}/back"), Value::Null).await;
    brought.settled().await;
    assert_eq!(brought.hers(&ann).await, hers, "going back keeps them too");
    assert!(brought.world.engine.has_volume(&volume));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_night_update_keeps_the_voice_allowed() {
    let brought = Box::pin(Brought::by(package(|_| {}))).await;
    let (ann, _) = Box::pin(brought.talking()).await;
    let hers = brought.hers(&ann).await;
    brought.world.turn_on().await;
    assert!(brought.world.sleep_through(night(1)).await);
    assert_eq!(brought.page().await["installed"], newest());
    assert_eq!(brought.hers(&ann).await, hers);
}

async fn terminal_of(host: &AgentHost, program: &str) -> Option<String> {
    let image = host.images.verified(program).await.ok()?.image;
    let labels = host.runtime.as_ref()?.labels(&image).await.ok()?;
    labels.get("dev.wordperch.terminal.sha256").cloned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_server_brings_its_terminal_to_an_installed_program_and_keeps_what_the_reader_gave() {
    let brought = Box::pin(Brought::by_a_server_with(package(|_| {}), Some(b"first"))).await;
    let World {
        home, vendor, engine, ..
    } = &brought.world;
    let first = Some(sha256(b"first"));
    assert_eq!(terminal_of(&brought.world.host, &brought.program).await, first);
    let (ann, volume) = Box::pin(brought.talking()).await;
    let (hers, installation) = (brought.hers(&ann).await, brought.installation());
    let downloads = brought.downloads();

    put_terminal(home, b"second");
    let restarted = agents(home, vendor, engine, brought.plugins.clone()).await;
    let second = Some(sha256(b"second"));
    for _ in 0..500 {
        if terminal_of(&restarted, &brought.program).await == second {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(terminal_of(&restarted, &brought.program).await, second);
    assert_eq!(brought.downloads(), downloads, "the saved download is used again");
    assert!(engine.has_volume(&volume), "she is still signed in");
    assert_eq!(brought.hers(&ann).await, hers);
    assert_eq!(brought.installation(), installation);
}
