use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use wordperch_intelligence::Intelligence;
use wordperch_plugins::Host;
use wordperch_plugins_api::folders::Lent;
use wordperch_plugins_api::host::{Host as Hosted, VOICE_SERVICE};
use wordperch_store::Store;
use wordperch_testkit::engine::{Program, Reaction, Transcript};
use wordperch_testkit::voice::{Calls, KEY, VoiceServer, run};
use wordperch_voice_api::checks::Service as _;
use wordperch_voice_api::{Connect as _, Service, VoiceAgent, VoiceFormat, voice_agent_checks};

use crate::app_server::AppServer;
use crate::world::{World, world};

pub(crate) struct Pretend {
    server: Mutex<AppServer>,
    gone: Arc<AtomicBool>,
}

impl Program for Pretend {
    fn start(&self, _spec: &Value) -> Option<Transcript> {
        *self.server.lock().unwrap() = AppServer::default();
        self.gone.store(false, Ordering::SeqCst);
        Some((0..64).fold(Transcript::new(0), |held, _| held.input()).held())
    }

    fn read(&self, _spec: &Value, bytes: &[u8]) -> Reaction {
        if self.gone.load(Ordering::SeqCst) {
            return Reaction::default().dies(1);
        }
        let mut server = self.server.lock().unwrap();
        let text = String::from_utf8_lossy(bytes);
        let stops = text.contains("thread/realtime/stop");
        let messages = text.lines().map(|line| serde_json::from_str(line).unwrap_or_default());
        let answers: Vec<Value> = messages.flat_map(|message: Value| server.hears(&message)).collect();
        let said = answers
            .iter()
            .fold(Reaction::default(), |out, answer| out.stdout(&format!("{answer}\n")));
        if stops { said.dies(0) } else { said }
    }
}

pub(crate) async fn linked() -> (World, Arc<AtomicBool>) {
    let world = world().await;
    world.link().await;
    let gone = Arc::new(AtomicBool::new(false));
    let program = Pretend {
        server: Mutex::default(),
        gone: Arc::clone(&gone),
    };
    world.engine.program(&world.image, Arc::new(program));
    (world, gone)
}

pub(crate) async fn format() -> VoiceFormat {
    let folder = tempfile::tempdir().unwrap();
    wordperch_store::migrate(folder.path(), &folder.path().join("assets")).unwrap();
    let store = Arc::new(Store::open(folder.path().join(wordperch_store::DATABASE_FILE)).unwrap());
    let host = host(&store, folder.path());
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf/wordperch-realtime.wasm");
    let bytes = std::fs::read(package).unwrap();
    let asked = wordperch_plugins::package::manifest(&bytes).unwrap().permissions;
    host.install(bytes.into()).await.unwrap();
    host.approve(VOICE_SERVICE, &asked).await.unwrap();
    host.voice_format(VOICE_SERVICE).unwrap()
}

pub(crate) async fn endpoint(server: &VoiceServer, key: Option<&str>) -> Arc<dyn VoiceAgent> {
    let service = Service {
        address: format!("ws://{}/v1", server.address()),
        ..Service::default()
    };
    Intelligence::connect(&service, key, &format().await).unwrap()
}

pub(crate) fn host(store: &Arc<Store>, folder: &Path) -> Host {
    wordperch_plugins::reviewed::set_developer(store, true).unwrap();
    let services = <Host as Hosted<_>>::services(Arc::clone(store), None, Lent::default()).unwrap();
    <Host as Hosted<_>>::open(folder.join("plugins"), services).unwrap()
}

pub(crate) const SAMPLE: &str = "hello-talk";

pub(crate) async fn install(host: &Host, server: &VoiceServer) {
    let sample = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/samples/hello-talk/hello-talk.wasm"
    );
    host.install(std::fs::read(sample).unwrap().into()).await.unwrap();
    let settings = [
        (
            wordperch_plugins::SERVICE_ADDRESS.to_owned(),
            format!("http://{}", server.address()),
        ),
        (wordperch_plugins::SERVICE_KEY.to_owned(), KEY.to_owned()),
    ];
    host.configure(SAMPLE, &settings).await.unwrap();
    let asked = ["text:read".to_owned(), "network:service".to_owned()];
    host.approve(SAMPLE, &asked).await.unwrap();
}

mod codex_talk {
    use super::*;

    async fn agent() -> Calls {
        let (world, gone) = linked().await;
        let agent = Arc::new(world.provider.voice().await.in_band());
        Calls {
            agent,
            reader: "ann",
            cut: Arc::new(move || {
                gone.store(true, Ordering::SeqCst);
                let _ = &world;
            }),
        }
    }

    voice_agent_checks!(agent(), run);
}

mod endpoint {
    use super::*;

    async fn agent() -> Calls {
        let server = VoiceServer::realtime().await.unwrap();
        Calls {
            agent: endpoint(&server, Some(KEY)).await,
            reader: "ann",
            cut: Arc::new(move || server.cut()),
        }
    }

    voice_agent_checks!(agent(), run);
}

mod sample {
    use super::*;
    use crate::hello_talk::TalkServer;

    async fn agent() -> Calls {
        let world = world().await;
        let make = || {
            let service: Box<dyn wordperch_voice_api::checks::Service + Send> = Box::new(TalkServer::default());
            service
        };
        let server = VoiceServer::start("/talk", None, Arc::new(make)).await.unwrap();
        let host = host(&world.store, world.folder());
        install(&host, &server).await;
        let plugged = host.voices().pop().unwrap();
        Calls {
            agent: Intelligence::plugged(plugged),
            reader: "ann",
            cut: Arc::new(move || {
                let _ = (&world, &host);
                server.cut();
            }),
        }
    }

    voice_agent_checks!(agent(), run);
}
