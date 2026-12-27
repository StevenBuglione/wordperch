use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use wordperch_providers::readers::ReaderProviders;
use wordperch_providers::unresolved;
use wordperch_providers_api::readers::{Access, Disconnected};

use crate::*;

const PAGE: &str = "https://chatgpt.test/sessions";

struct OpenAi {
    address: String,
    asked: oneshot::Receiver<Value>,
    answer: oneshot::Sender<u16>,
}

async fn question(stream: &mut TcpStream) -> Value {
    let mut read = Vec::new();
    loop {
        let mut piece = [0; 4096];
        let size = stream.read(&mut piece).await.unwrap();
        assert!(size > 0, "the question was cut off");
        read.extend_from_slice(piece.get(..size).unwrap());
        let text = String::from_utf8_lossy(&read);
        let body = text.split_once("\r\n\r\n").map(|(_, body)| body);
        if let Some(body) = body.and_then(|body| serde_json::from_str(body).ok()) {
            return body;
        }
    }
}

impl OpenAi {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/oauth/revoke", listener.local_addr().unwrap());
        let (heard, asked) = oneshot::channel();
        let (answer, answered) = oneshot::channel();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            heard.send(question(&mut stream).await).unwrap();
            let Ok(status): Result<u16, _> = answered.await else {
                return;
            };
            let reply = format!("HTTP/1.1 {status} Answer\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            stream.write_all(reply.as_bytes()).await.unwrap();
        });
        Self { address, asked, answer }
    }
}

impl World {
    fn connections(&self, revoke: Option<String>) -> ReaderProviders {
        let provider = CodexProvider::revoking(self.hosting.clone(), self.vault.clone(), None, quick(), revoke);
        ReaderProviders::new(Arc::new(provider))
            .remembering(&self.store)
            .ending_access_at(Some(PAGE.into()))
    }

    fn unresolved(&self) -> Vec<(String, Option<String>, bool)> {
        let restarted = Store::open(self.dir.path().join(DATABASE_FILE)).unwrap();
        let left = restarted.read(|db| unresolved::of(db, "ann")).unwrap();
        left.into_iter().map(|one| (one.label, one.page, one.held)).collect()
    }
}

const fn gone(access: Option<Access>) -> Disconnected {
    Disconnected { removed: true, access }
}

fn waiting() -> Vec<(String, Option<String>, bool)> {
    vec![("ChatGPT".into(), Some(PAGE.into()), false)]
}

#[tokio::test]
async fn openai_ends_the_sign_in_when_the_reader_disconnects() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let openai = OpenAi::start().await;
    openai.answer.send(200).unwrap();
    let connections = world.connections(Some(openai.address));
    assert_eq!(
        connections.disconnect("ann").await.unwrap(),
        gone(Some(Access::Revoked))
    );
    let asked = openai.asked.await.unwrap();
    let sign_in: Value = serde_json::from_slice(&auth("acct-1", 1)).unwrap();
    assert_eq!(asked["token"], sign_in["tokens"]["refresh_token"]);
    assert_eq!(asked["token_type_hint"], "refresh_token");
    assert_eq!(world.vault.state("ann").await, None);
    assert_eq!(world.unresolved(), []);
}

#[tokio::test]
async fn a_sign_in_openai_did_not_end_is_still_shown_after_a_restart_until_it_is_settled() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let openai = OpenAi::start().await;
    openai.answer.send(503).unwrap();
    let connections = world.connections(Some(openai.address));
    assert_eq!(
        connections.disconnect("ann").await.unwrap(),
        gone(Some(Access::Unresolved))
    );
    assert_eq!(
        world.vault.state("ann").await,
        None,
        "the copy here is gone all the same"
    );
    assert_eq!(world.unresolved(), waiting());
    let nobody = world.connections(Some("http://127.0.0.1:9/oauth/revoke".into()));
    assert_eq!(nobody.disconnect("ann").await.unwrap(), gone(None));
    assert_eq!(
        world.unresolved(),
        waiting(),
        "nothing was connected, so nothing changed"
    );
    world.link(&auth("acct-1", 2)).await;
    let openai = OpenAi::start().await;
    openai.answer.send(200).unwrap();
    let later = world.connections(Some(openai.address));
    assert_eq!(later.disconnect("ann").await.unwrap(), gone(Some(Access::Revoked)));
    assert_eq!(world.unresolved(), waiting(), "another sign-in ended, not this one");
    world
        .store
        .write(|db| unresolved::settle(db, "ann", codex::PROVIDER))
        .unwrap();
    assert_eq!(world.unresolved(), []);
}

#[tokio::test]
async fn a_server_that_stops_while_it_asks_openai_does_not_forget() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let openai = OpenAi::start().await;
    let connections = world.connections(Some(openai.address));
    let leaving = tokio::spawn(async move { connections.disconnect("ann").await });
    openai.asked.await.unwrap();
    leaving.abort();
    assert!(leaving.await.unwrap_err().is_cancelled());
    assert_eq!(world.vault.state("ann").await, None);
    assert_eq!(world.unresolved(), waiting());
    drop(openai.answer);
}

#[tokio::test]
async fn without_a_way_to_end_it_there_only_the_copy_here_is_gone() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let connections = world.connections(None);
    assert_eq!(connections.disconnect("ann").await.unwrap(), gone(Some(Access::Open)));
    assert_eq!(connections.access_page(), Some(PAGE));
    assert_eq!(world.unresolved(), []);
}
