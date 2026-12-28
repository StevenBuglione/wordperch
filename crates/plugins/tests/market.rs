#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;
#[path = "market/missing.rs"]
mod missing;
#[path = "market/moving.rs"]
mod moving;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{LAB, LAB_PERMISSIONS, Lab, lab_with};
use wordperch_artifacts::signing::{Keys, decode_key, key_id};
use wordperch_contract::types::{
    MarketplaceCategory, MarketplaceGet, MarketplaceItem, MarketplaceState, PluginChangeHow, PluginStatus,
    PluginUpdateKind,
};
use wordperch_core::language::Language;
use wordperch_harness_api::Harnesses as _;
use wordperch_plugins::harness::Installed;
use wordperch_plugins::market::Market;
use wordperch_plugins::package::sha256;
use wordperch_plugins::registry::wire::RegistryInput;
use wordperch_plugins::registry::{BLOCKED, Error, Registries};
use wordperch_plugins::shelf::{BLOCKED_FILE, CATALOG_FILE, Shelf};
use wordperch_plugins_api::host::{KAVITA, S3_STORAGE, VOICE_SERVICE};
use wordperch_plugins_api::market::Decision;
use wordperch_testkit::registry::{Artifact, Entry, Registry, Serving, Signing};

const CLAUDE: &str = "wordperch-claude";
const FILES: &str = "wordperch-music-files";
const FILMS: &str = "wordperch-video-files";
const KIND: PluginUpdateKind = PluginUpdateKind::Plugin;

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf")
}

struct Shop {
    lab: Lab,
    shelf: tempfile::TempDir,
    keys: Keys,
}

impl Shop {
    fn new() -> Self {
        let lab = Lab::new(|_| {});
        wordperch_plugins::reviewed::set_developer(&lab.store, false).unwrap();
        Self {
            lab,
            shelf: tempfile::tempdir().unwrap(),
            keys: Keys::new(),
        }
    }

    fn registries(&self) -> Registries {
        Registries::new(Arc::clone(&self.lab.store))
            .unwrap()
            .allowing_loopback_http_for_tests()
            .trusting_for_tests(self.keys.clone())
    }

    fn market(&self, folder: &Path, vouched: &[String]) -> Market {
        let stock = Shelf::new(Some(folder.to_owned()), &[]).vouching_for_tests(vouched);
        Market::with_shelf(
            Arc::clone(&self.lab.store),
            self.lab.host.clone(),
            self.registries(),
            stock,
        )
    }

    fn shipping(&self) -> Market {
        self.market(&repository(), &[])
    }

    fn stocked(&self, version: &str, permissions: &[&str]) -> Market {
        self.stocked_with(LAB, &lab_with(version, LAB, permissions))
    }

    fn stocked_with(&self, id: &str, bytes: &[u8]) -> Market {
        std::fs::write(self.shelf.path().join("lab.wasm"), bytes).unwrap();
        let catalog = serde_json::json!({"format": 1, "items": [{
            "id": id, "file": "lab.wasm", "category": "BOOK_DETAILS", "icon": "lab", "name": "The Lab",
            "summary": "One line", "gets": ["Something"], "know": [], "sees": ["Titles"],
        }]});
        std::fs::write(self.shelf.path().join(CATALOG_FILE), catalog.to_string()).unwrap();
        self.market(self.shelf.path(), &[sha256(bytes)])
    }

    fn block(&self, serial: i64, more: &serde_json::Value, by: Option<&Registry>) {
        let mut list = serde_json::json!({"format": 1, "serial": serial});
        list.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let body = list.to_string();
        std::fs::write(self.shelf.path().join(BLOCKED_FILE), &body).unwrap();
        let signature = self.shelf.path().join("blocked.json.sigstore");
        drop(std::fs::remove_file(&signature));
        if let Some(by) = by {
            std::fs::write(signature, by.signature(body.as_bytes()).unwrap()).unwrap();
        }
    }

    fn trust(&mut self, registry: &Registry) {
        let raw = decode_key(&registry.public_key()).unwrap();
        self.keys.insert(key_id(&raw), raw.to_vec());
    }

    fn add(&self, registry: &Registry) -> String {
        let input = RegistryInput {
            channel: None,
            access: None,
            label: "Stand-in".into(),
            url: registry.address(),
            public_keys: vec![registry.public_key()],
        };
        self.registries().add(&input).unwrap().id
    }
}

fn asked(version: &str, permissions: &[&str]) -> MarketplaceGet {
    MarketplaceGet {
        receipt: None,
        version: version.into(),
        permissions: permissions.iter().map(|p| (*p).to_owned()).collect(),
        registry: None,
        terms: None,
        allow: false,
    }
}

async fn item(market: &Market, id: &str) -> MarketplaceItem {
    let offers = market.offers(Language::English).await.unwrap().offers;
    offers
        .into_iter()
        .map(|offer| offer.item)
        .find(|one| one.id == id)
        .unwrap()
}

fn code<T: std::fmt::Debug>(result: Result<T, Error>) -> &'static str {
    match result.unwrap_err() {
        Error::Refused(failure) => failure.code,
        Error::Store(_) => "store",
    }
}

fn row(id: &str, version: &str, permissions: &[&str]) -> Entry {
    let mut entry = Entry::new(id, version, lab_with(version, id, permissions).to_vec());
    entry.permissions = permissions.iter().map(|p| (*p).to_owned()).collect();
    entry
}

const OWNER: PluginChangeHow = PluginChangeHow::Owner;
const ALONE: PluginChangeHow = PluginChangeHow::Automatic;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_marketplace_works_with_nothing_to_paste_and_nothing_installed() {
    let shop = Shop::new();
    let market = shop.shipping();
    let offers = market.offers(Language::English).await.unwrap();
    assert_eq!(offers.unread, []);
    let shown: Vec<_> = offers
        .offers
        .iter()
        .map(|offer| (offer.item.id.as_str(), offer.item.category, offer.item.state))
        .collect();
    assert_eq!(
        shown,
        [
            ("wordperch-codex", MarketplaceCategory::Ai, MarketplaceState::Get),
            (CLAUDE, MarketplaceCategory::Ai, MarketplaceState::Get),
            ("wordperch-opencode", MarketplaceCategory::Ai, MarketplaceState::Get),
            ("wordperch-stump", MarketplaceCategory::Libraries, MarketplaceState::Get),
            ("openlibrary", MarketplaceCategory::BookDetails, MarketplaceState::Get),
            ("wikipedia", MarketplaceCategory::BookDetails, MarketplaceState::Get),
            (FILES, MarketplaceCategory::Other, MarketplaceState::Get),
            (FILMS, MarketplaceCategory::Other, MarketplaceState::Get),
            (KAVITA, MarketplaceCategory::Libraries, MarketplaceState::Get),
            (S3_STORAGE, MarketplaceCategory::Other, MarketplaceState::Get),
            (VOICE_SERVICE, MarketplaceCategory::Voices, MarketplaceState::Get),
        ]
    );
    assert_eq!(market.connectors(), []);
    let harnesses = Installed::new(Some(shop.lab.host.clone()));
    for program in ["claude", "codex", "opencode"] {
        assert!(harnesses.find(program).await.is_err(), "{program} isn't in the server");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn getting_an_ai_connector_installs_and_approves_it_as_reviewed() {
    let shop = Shop::new();
    let market = shop.shipping();
    let info = market.get(CLAUDE, &asked("1.1.3", &[]), OWNER).await.unwrap();
    assert_eq!((info.status, info.reviewed), (PluginStatus::Active, Some(true)));
    let connectors = market.connectors();
    assert_eq!(
        (connectors[0].program.as_str(), connectors[0].name.as_str()),
        ("claude", "Claude")
    );
    let harnesses = Installed::new(Some(shop.lab.host.clone()));
    assert!(harnesses.find("claude").await.is_ok());
    assert!(harnesses.find("codex").await.is_err());
    assert_eq!(item(&market, CLAUDE).await.state, MarketplaceState::Installed);
    market.get(CLAUDE, &asked("1.1.3", &[]), OWNER).await.unwrap();
    assert_eq!(code(market.go_back(CLAUDE).await), "invalid_plugin_request");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_get_must_match_what_the_owner_saw() {
    let shop = Shop::new();
    let market = shop.stocked("1.0.0", LAB_PERMISSIONS);
    for (request, refused) in [
        (asked("0.9.0", LAB_PERMISSIONS), "item_changed"),
        (asked("1.0.0", &[]), "permissions_changed"),
    ] {
        assert_eq!(code(market.get(LAB, &request, OWNER).await), refused);
    }
    assert_eq!(
        code(market.get("nothing", &asked("1.0.0", &[]), OWNER).await),
        "item_not_found"
    );
    assert_eq!(shop.lab.host.list().unwrap(), []);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn go_back_returns_to_the_version_before_and_is_never_undone_automatically() {
    let shop = Shop::new();
    let first = shop.stocked("1.0.0", LAB_PERMISSIONS);
    first.get(LAB, &asked("1.0.0", LAB_PERMISSIONS), OWNER).await.unwrap();
    let market = shop.stocked("1.1.0", LAB_PERMISSIONS);
    let updates = market.updates(Language::English).await.unwrap();
    assert_eq!(
        (updates[0].from.as_str(), updates[0].to.as_str(), updates[0].automatic),
        ("1.0.0", "1.1.0", true)
    );
    let request = asked("1.1.0", LAB_PERMISSIONS);
    let info = market.get(LAB, &request, ALONE).await.unwrap();
    assert_eq!((info.version.as_str(), info.status), ("1.1.0", PluginStatus::Active));
    assert_eq!(market.updates(Language::English).await.unwrap(), []);
    assert!(market.recent().unwrap()[0].can_go_back);

    let back = market.go_back(LAB).await.unwrap();
    assert_eq!((back.version.as_str(), back.status), ("1.0.0", PluginStatus::Active));
    assert_eq!(back.reviewed, Some(true));
    let update = market.updates(Language::English).await.unwrap().remove(0);
    assert!(update.rejected && !update.automatic);
    assert_eq!(code(market.get(LAB, &request, ALONE).await), "update_rejected");
    let recent = market.recent().unwrap();
    let hows: Vec<_> = recent.iter().map(|change| (change.how, change.can_go_back)).collect();
    assert_eq!(hows, [(PluginChangeHow::WentBack, false), (ALONE, false)]);

    let again = market.get(LAB, &request, OWNER).await.unwrap();
    assert_eq!(again.version, "1.1.0", "the owner may still choose it");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_version_that_does_not_start_leaves_the_old_one_running() {
    let shop = Shop::new();
    let first = shop.stocked("1.0.0", LAB_PERMISSIONS);
    first.get(LAB, &asked("1.0.0", LAB_PERMISSIONS), OWNER).await.unwrap();
    let fewer = &LAB_PERMISSIONS[..3];
    let market = shop.stocked("1.1.0", fewer);
    let refused = market.get(LAB, &asked("1.1.0", fewer), OWNER).await.unwrap_err();
    assert!(refused.to_string().contains("so 1.0.0 is still in use"), "{refused}");
    let info = shop.lab.host.info(LAB).unwrap().unwrap();
    assert_eq!((info.version.as_str(), info.status), ("1.0.0", PluginStatus::Active));
    assert_eq!(info.granted.unwrap().len(), LAB_PERMISSIONS.len());
    assert_eq!(market.recent().unwrap(), []);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_version_that_asks_for_more_waits_while_the_old_one_works() {
    let shop = Shop::new();
    let first = shop.stocked("1.0.0", LAB_PERMISSIONS);
    first.get(LAB, &asked("1.0.0", LAB_PERMISSIONS), OWNER).await.unwrap();
    let more: Vec<&str> = LAB_PERMISSIONS.iter().copied().chain(["network:new.example"]).collect();
    let market = shop.stocked("1.1.0", &more);
    let update = market.updates(Language::English).await.unwrap().remove(0);
    assert_eq!(update.asks, ["Connect to new.example"]);
    assert!(!update.automatic);
    let mut request = asked("1.1.0", &more);
    assert_eq!(code(market.get(LAB, &request, OWNER).await), "update_needs_approval");
    request.allow = true;
    assert_eq!(
        code(market.get(LAB, &request, ALONE).await),
        "update_needs_approval",
        "nobody allows it at night"
    );
    assert_eq!(shop.lab.host.info(LAB).unwrap().unwrap().version, "1.0.0");
    market.decide(KIND, LAB, "1.1.0", Some(Decision::Later)).unwrap();
    assert!(market.updates(Language::English).await.unwrap()[0].later);
    let info = market.get(LAB, &request, OWNER).await.unwrap();
    assert_eq!((info.version.as_str(), info.status), ("1.1.0", PluginStatus::Active));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_custom_plugin_never_updates_itself() {
    let shop = Shop::new();
    wordperch_plugins::reviewed::set_developer(&shop.lab.store, true).unwrap();
    let registry = Registry::start(vec![row(LAB, "1.0.0", LAB_PERMISSIONS)]).unwrap();
    let id = shop.add(&registry);
    let market = shop.shipping();
    let mut request = asked("1.0.0", LAB_PERMISSIONS);
    request.registry = Some(id);
    request.receipt = item(&market, LAB).await.release.map(|r| r.receipt);
    assert!(!item(&market, LAB).await.reviewed);
    market.get(LAB, &request, OWNER).await.unwrap();
    registry.set_entries(vec![row(LAB, "1.1.0", LAB_PERMISSIONS)]);
    let update = market.updates(Language::English).await.unwrap().remove(0);
    assert_eq!((update.to.as_str(), update.automatic), ("1.1.0", false));
    request.version = "1.1.0".into();
    assert_eq!(code(market.get(LAB, &request, OWNER).await), "plugin_release_changed");
    request.receipt = update.release.map(|r| r.receipt);
    assert_eq!(code(market.get(LAB, &request, ALONE).await), "update_not_automatic");
    assert_eq!(shop.lab.host.info(LAB).unwrap().unwrap().version, "1.0.0");
    market.get(LAB, &request, OWNER).await.unwrap();
    market.go_back(LAB).await.unwrap();
    assert!(market.updates(Language::English).await.unwrap()[0].rejected);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_registry_signed_by_wordperch_may_update_a_reviewed_plugin() {
    let mut shop = Shop::new();
    let registry = Registry::start(vec![row(LAB, "1.0.0", LAB_PERMISSIONS)]).unwrap();
    shop.trust(&registry);
    let id = shop.add(&registry);
    let market = shop.shipping();
    let mut request = asked("1.0.0", LAB_PERMISSIONS);
    request.registry = Some(id);
    request.receipt = item(&market, LAB).await.release.map(|r| r.receipt);
    market.get(LAB, &request, OWNER).await.unwrap();
    registry.set_entries(vec![row(LAB, "1.1.0", LAB_PERMISSIONS)]);
    assert!(market.updates(Language::English).await.unwrap()[0].automatic);
    request.version = "1.1.0".into();
    request.receipt = item(&market, LAB).await.release.map(|r| r.receipt);
    let info = market.get(LAB, &request, ALONE).await.unwrap();
    assert_eq!((info.version.as_str(), info.reviewed), ("1.1.0", Some(true)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_blocked_version_is_refused_and_an_installed_one_stops() {
    let mut shop = Shop::new();
    let wordperch = Registry::start(Vec::new()).unwrap();
    shop.trust(&wordperch);
    let market = shop.stocked("1.0.0", LAB_PERMISSIONS);
    let request = asked("1.0.0", LAB_PERMISSIONS);
    market.get(LAB, &request, OWNER).await.unwrap();
    let list = serde_json::json!({"versions": [{"plugin": LAB, "version": "1.0.0", "reason": "It lost notes."}]});

    shop.block(2, &list, None);
    market.refresh_blocks().await.unwrap();
    assert!(shop.lab.host.plugin(LAB).is_some(), "an unsigned list is ignored");
    let stranger = Registry::start(Vec::new()).unwrap();
    shop.block(2, &list, Some(&stranger));
    market.refresh_blocks().await.unwrap();
    assert!(shop.lab.host.plugin(LAB).is_some(), "so is one signed by someone else");

    shop.block(2, &list, Some(&wordperch));
    market.refresh_blocks().await.unwrap();
    assert!(shop.lab.host.plugin(LAB).is_none());
    let info = shop.lab.host.info(LAB).unwrap().unwrap();
    let why = "WordPerch blocked this version: It lost notes.";
    assert_eq!(
        (info.status, info.blocked.as_deref()),
        (PluginStatus::Disabled, Some(why))
    );
    let shown = item(&market, LAB).await;
    assert_eq!(
        (shown.state, shown.problem.as_deref()),
        (MarketplaceState::Blocked, Some(why))
    );
    assert_eq!(code(market.get(LAB, &request, OWNER).await), "plugin_blocked");
    assert!(shop.lab.host.approve(LAB, &request.permissions).await.is_err());

    shop.block(1, &serde_json::json!({}), Some(&wordperch));
    market.refresh_blocks().await.unwrap();
    assert!(shop.lab.host.plugin(LAB).is_none(), "an older list can't unblock it");
    std::fs::remove_file(shop.shelf.path().join(BLOCKED_FILE)).unwrap();
    market.refresh_blocks().await.unwrap();
    assert!(shop.lab.host.plugin(LAB).is_none(), "nor can a missing one");

    let fixed = shop.stocked("1.0.1", LAB_PERMISSIONS);
    assert_eq!(item(&fixed, LAB).await.state, MarketplaceState::Update);
    fixed.get(LAB, &asked("1.0.1", LAB_PERMISSIONS), ALONE).await.unwrap();
    assert!(shop.lab.host.plugin(LAB).is_some());
    assert!(fixed.go_back(LAB).await.unwrap_err().to_string().contains(why));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_registrys_own_block_list_reaches_only_its_plugins() {
    let shop = Shop::new();
    wordperch_plugins::reviewed::set_developer(&shop.lab.store, true).unwrap();
    let registry = Registry::start(vec![row("fixture.theirs", "1.0.0", LAB_PERMISSIONS)]).unwrap();
    let id = shop.add(&registry);
    let market = shop.stocked("1.0.0", LAB_PERMISSIONS);
    let mut request = asked("1.0.0", LAB_PERMISSIONS);
    market.get(LAB, &request, OWNER).await.unwrap();
    request.registry = Some(id);
    request.receipt = item(&market, "fixture.theirs").await.release.map(|r| r.receipt);
    market.get("fixture.theirs", &request, OWNER).await.unwrap();
    let publish = |serial: i64, signing| {
        let list = serde_json::json!({"format": 1, "serial": serial,
            "keys": [{"id": registry.key_id(), "reason": "The key leaked."}],
            "versions": [{"plugin": LAB, "version": "1.0.0", "reason": "Not theirs to block."}]});
        registry.set_artifacts(vec![Artifact {
            repository: "plugins".into(),
            tag: "blocked".into(),
            media: BLOCKED.into(),
            bytes: list.to_string().into_bytes(),
            signing,
            serving: Serving::Exact,
        }]);
    };
    publish(1, Signing::Foreign);
    market.refresh_blocks().await.unwrap();
    assert!(shop.lab.host.plugin("fixture.theirs").is_some());
    publish(1, Signing::Registry);
    market.refresh_blocks().await.unwrap();
    assert!(shop.lab.host.plugin("fixture.theirs").is_none());
    assert!(shop.lab.host.plugin(LAB).is_some());
    assert_eq!(
        code(market.get("fixture.theirs", &request, OWNER).await),
        "plugin_blocked"
    );
    assert_eq!(item(&market, "fixture.theirs").await.state, MarketplaceState::Blocked);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connectors_in_use_are_adopted_once_and_a_missing_shelf_is_tried_again() {
    let shop = Shop::new();
    let used = ["claude".to_owned(), "opencode".to_owned()];
    let missing = shop.market(Path::new("/nowhere/shelf"), &[]);
    assert_eq!(code(missing.adopt(&used).await), "shelf_unavailable");
    assert_eq!(shop.lab.host.list().unwrap(), []);

    let market = shop.shipping();
    assert_eq!(market.adopt(&[]).await.unwrap(), Vec::<String>::new());
    assert_eq!(market.adopt(&used).await.unwrap(), used);
    let programs: Vec<String> = market.connectors().into_iter().map(|one| one.program).collect();
    assert_eq!(programs, used);
    assert_eq!(market.adopt(&used).await.unwrap(), Vec::<String>::new());
    shop.lab.host.uninstall(CLAUDE, false).await.unwrap();
    assert_eq!(market.adopt(&used).await.unwrap(), Vec::<String>::new());
    assert_eq!(market.connectors().len(), 1, "a removed one stays removed");
}

#[test]
fn automatic_updates_are_off_until_the_owner_turns_them_on() {
    let shop = Shop::new();
    let market = shop.shipping();
    assert!(!market.automatic().unwrap());
    market.set_automatic(true).unwrap();
    assert!(market.automatic().unwrap());
    market.set_automatic(false).unwrap();
    assert!(!market.automatic().unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_source_installed_from_a_file_stands_with_the_other_sources() {
    let shop = Shop::new();
    wordperch_plugins::reviewed::set_developer(&shop.lab.store, true).unwrap();
    let market = shop.shipping();
    let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/samples/hello-facts/hello-facts.wasm");
    let bytes = std::fs::read(sample).unwrap();
    shop.lab.host.install(bytes.into()).await.unwrap();
    let offers = market.offers(Language::English).await.unwrap().offers;
    let item = &offers.iter().find(|offer| offer.item.id == "hello-facts").unwrap().item;
    assert_eq!(
        (item.category, item.state),
        (MarketplaceCategory::BookDetails, MarketplaceState::NeedsApproval)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn approval_for_the_same_version_cannot_move_to_other_bytes() {
    let shop = Shop::new();
    wordperch_plugins::reviewed::set_developer(&shop.lab.store, true).unwrap();
    let registry = Registry::start(vec![row(LAB, "1.0.0", LAB_PERMISSIONS)]).unwrap();
    let id = shop.add(&registry);
    let market = shop.shipping();
    let mut request = asked("1.0.0", LAB_PERMISSIONS);
    request.registry = Some(id);
    assert_eq!(code(market.get(LAB, &request, OWNER).await), "plugin_release_changed");
    request.receipt = item(&market, LAB).await.release.map(|r| r.receipt);
    let mut swapped = row(LAB, "1.0.0", LAB_PERMISSIONS);
    swapped.bytes.push(0);
    registry.set_entries(vec![swapped]);
    assert_eq!(code(market.get(LAB, &request, OWNER).await), "plugin_release_changed");
    assert!(shop.lab.host.info(LAB).unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn after_an_interrupted_origin_write_only_the_activated_hash_is_adopted() {
    for matches in [true, false] {
        let shop = Shop::new();
        let store = &shop.lab.store;
        wordperch_plugins::reviewed::set_developer(store, true).unwrap();
        let registry = Registry::start(vec![row(LAB, "1.0.0", LAB_PERMISSIONS)]).unwrap();
        let id = shop.add(&registry);
        let market = shop.shipping();
        let mut request = asked("1.0.0", LAB_PERMISSIONS);
        request.registry = Some(id);
        request.receipt = item(&market, LAB).await.release.map(|r| r.receipt);
        store.write(|db| -> Result<(), Error> {
            db.execute_batch("CREATE TRIGGER interrupt BEFORE INSERT ON plugin_registry_install BEGIN SELECT RAISE(ABORT, 'interrupted'); END;")?;
            Ok(())
        }).unwrap();
        assert!(market.get(LAB, &request, OWNER).await.is_err());
        drop(market);
        assert_eq!(shop.lab.host.info(LAB).unwrap().unwrap().version, "1.0.0");
        store.write(|db| -> Result<(), Error> {
            db.execute_batch("DROP TRIGGER interrupt;")?;
            db.execute("UPDATE server_setting SET value=json_set(value,'$.sha256','different') WHERE name='plugin.registry.activating' AND NOT ?",[matches])?;
            Ok(())
        }).unwrap();
        shop.shipping().offers(Language::English).await.unwrap();
        shop.registries().remove(request.registry.as_deref().unwrap()).unwrap();
        let recovered = item(&shop.shipping(), LAB).await;
        assert_eq!(recovered.release.is_some(), matches);
        store
            .read(|db| -> Result<(), Error> {
                let count: i32 = db.query_row(
                    "SELECT count(*) FROM plugin_registry_install WHERE plugin_id=?",
                    [LAB],
                    |r| r.get(0),
                )?;
                assert_eq!(count, i32::from(matches));
                let pending: i32 = db.query_row(
                    "SELECT count(*) FROM server_setting WHERE name='plugin.registry.activating'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(pending, 0);
                Ok(())
            })
            .unwrap();
    }
}

#[test]
fn contract_snapshots_match_the_offline_components() {
    let shelf = repository();
    let contracts = shelf.parent().unwrap().join("contract-fixtures");
    let catalog: serde_json::Value = serde_json::from_slice(&std::fs::read(shelf.join(CATALOG_FILE)).unwrap()).unwrap();
    let mut files: std::collections::BTreeSet<_> = std::fs::read_dir(&contracts)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    for item in catalog["items"].as_array().unwrap() {
        let id = item["id"].as_str().unwrap();
        let file = contracts.join(format!("{id}.json"));
        assert!(files.remove(&file), "{id}");
        let expected: wordperch_plugins::manifest::Manifest =
            serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let bytes = std::fs::read(shelf.join(format!("{id}.wasm"))).unwrap();
        let manifest = wordperch_plugins::package::manifest(&bytes).unwrap();
        assert_eq!(id, manifest.id);
        assert_eq!(expected, manifest, "{id}");
    }
    assert!(files.is_empty(), "{files:?}");
}
