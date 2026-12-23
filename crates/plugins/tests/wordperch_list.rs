#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use common::{ANN, LAB, LAB_PERMISSIONS, Lab, lab_with};
use wordperch_contract::types::{MarketplaceGet, MarketplaceItem, MarketplaceState, PluginChangeHow, PluginInfo};
use wordperch_plugins::market::Market;
use wordperch_plugins::package::sha256;
use wordperch_plugins::registry::{BLOCKED, Error, Registries, WORDPERCH_LIST, WORDPERCH_LIST_HOSTS};
use wordperch_plugins::shelf::{CATALOG_FILE, Shelf};
use wordperch_testkit::registry::{Artifact, Entry, Registry, Serving, Signing};

const ELSE: &str = "fixture.listed";
const HOSTS: &[&str] = &["127.0.0.1"];
const START: i64 = 1_766_000_000;

struct Reader {
    lab: Lab,
    shelf: tempfile::TempDir,
    clock: Arc<AtomicI64>,
    market: Market,
    registries: Registries,
}

fn row(id: &str, version: &str) -> Entry {
    let mut entry = Entry::new(id, version, lab_with(version, id, LAB_PERMISSIONS).to_vec());
    entry.permissions = LAB_PERMISSIONS.iter().map(|p| (*p).to_owned()).collect();
    entry
}

fn list(entries: Vec<Entry>) -> Registry {
    let list = Registry::start(entries).unwrap();
    list.number(1);
    list
}

fn shelve(shelf: &std::path::Path, version: &str) -> String {
    let bytes = lab_with(version, LAB, LAB_PERMISSIONS);
    std::fs::write(shelf.join("lab.wasm"), &bytes).unwrap();
    let catalog = serde_json::json!({"format": 1, "items": [{
        "id": LAB, "file": "lab.wasm", "category": "BOOK_DETAILS", "icon": "lab", "name": "The Lab",
        "summary": "One line", "gets": ["Something"], "know": [], "sees": ["Titles"],
    }]});
    std::fs::write(shelf.join(CATALOG_FILE), catalog.to_string()).unwrap();
    sha256(&bytes)
}

impl Reader {
    fn new(address: &str, keys: &[&str]) -> Self {
        let lab = Lab::new(|_| {});
        wordperch_plugins::reviewed::set_developer(&lab.store, false).unwrap();
        let shelf = tempfile::tempdir().unwrap();
        let vouched = shelve(shelf.path(), "1.0.0");
        let clock = Arc::new(AtomicI64::new(START));
        let (registries, market) = open(&lab, &clock, &shelf, &vouched, address, keys);
        Self {
            lab,
            shelf,
            clock,
            market,
            registries,
        }
    }

    fn of(list: &Registry) -> Self {
        Self::new(&list.address(), &[&list.public_key()])
    }

    fn upgraded(&mut self, address: &str, keys: &[&str]) {
        let vouched = shelve(self.shelf.path(), "1.0.0");
        (self.registries, self.market) = open(&self.lab, &self.clock, &self.shelf, &vouched, address, keys);
    }

    fn later(&self) {
        self.clock.fetch_add(3600, Ordering::Relaxed);
    }

    async fn item(&self, id: &str) -> Option<MarketplaceItem> {
        self.later();
        let offers = self.market.offers().await.unwrap().offers;
        offers.into_iter().map(|offer| offer.item).find(|item| item.id == id)
    }

    async fn unread(&self) -> Vec<(String, String)> {
        self.later();
        let unread = self.market.offers().await.unwrap().unread;
        unread.into_iter().map(|one| (one.label, one.problem)).collect()
    }

    async fn get(&self, id: &str, version: &str) -> Result<PluginInfo, Error> {
        let request = MarketplaceGet {
            version: version.into(),
            permissions: LAB_PERMISSIONS.iter().map(|p| (*p).to_owned()).collect(),
            registry: Some("wordperch".into()),
            terms: None,
            allow: false,
        };
        self.market.get(id, &request, PluginChangeHow::Owner).await
    }
}

fn open(
    lab: &Lab,
    clock: &Arc<AtomicI64>,
    shelf: &tempfile::TempDir,
    vouched: &str,
    address: &str,
    keys: &[&str],
) -> (Registries, Market) {
    let clock = Arc::clone(clock);
    let registries = Registries::new(Arc::clone(&lab.store))
        .unwrap()
        .with_clock(move || clock.load(Ordering::Relaxed))
        .allowing_loopback_http_for_tests()
        .pinning_for_tests(address, HOSTS, keys)
        .unwrap();
    let stock = Shelf::new(Some(shelf.path().to_owned()), &[]).vouching_for_tests(&[vouched.to_owned()]);
    let market = Market::with_shelf(Arc::clone(&lab.store), lab.host.clone(), registries.clone(), stock);
    (registries, market)
}

fn code<T: std::fmt::Debug>(result: Result<T, Error>) -> &'static str {
    match result.unwrap_err() {
        Error::Refused(failure) => failure.code,
        Error::Store(_) => "store",
    }
}

fn block(list: &Registry, serial: i64, more: &serde_json::Value, signing: Signing) {
    let mut body = serde_json::json!({"format": 1, "serial": serial});
    body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    list.set_artifacts(vec![Artifact {
        repository: "plugins".into(),
        tag: "blocked".into(),
        media: BLOCKED.into(),
        bytes: body.to_string().into_bytes(),
        signing,
        serving: Serving::Exact,
    }]);
}

fn version(id: &str, version: &str) -> serde_json::Value {
    serde_json::json!({"versions": [{"plugin": id, "version": version, "reason": "It lost notes."}]})
}

#[test]
fn the_list_lives_on_github_only() {
    let host = WORDPERCH_LIST.split('/').next().unwrap();
    assert!(WORDPERCH_LIST_HOSTS.contains(&host));
    assert_eq!(WORDPERCH_LIST, WORDPERCH_LIST.to_lowercase());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_key_pinned_nothing_is_asked_for() {
    let list = list(vec![row(ELSE, "1.0.0")]);
    let reader = Reader::new(&list.address(), &[]);
    assert!(reader.item(ELSE).await.is_none());
    assert_eq!(reader.item(LAB).await.unwrap().state, MarketplaceState::Get);
    assert_eq!(reader.unread().await, []);
    reader.market.refresh_blocks().await.unwrap();
    assert_eq!(code(reader.get(ELSE, "1.0.0").await), "registry_not_found");
    assert_eq!(list.requests(), [""; 0]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pinned_key_brings_the_list_with_nothing_to_paste() {
    let list = list(vec![row(ELSE, "1.0.0")]);
    let reader = Reader::of(&list);
    let shown = reader.item(ELSE).await.unwrap();
    assert_eq!(
        (shown.state, shown.reviewed, shown.registry.as_deref()),
        (MarketplaceState::Get, true, Some("wordperch"))
    );
    let info = reader.get(ELSE, "1.0.0").await.unwrap();
    assert_eq!(info.reviewed, Some(true));
    assert!(reader.lab.host.plugin(ELSE).is_some());

    let gate = reader.registries.gate(false, Some(ANN)).unwrap();
    assert!(gate.serves(ELSE), "it serves everyone, like a plugin from the shelf");
    let chosen = reader.registries.for_reader(ANN, &reader.lab.host).unwrap();
    assert_eq!(chosen.plugins.len(), 0);
    assert_eq!(reader.registries.registries().unwrap().registries.len(), 0);
    assert!(!reader.registries.remove("wordperch").unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_list_brings_a_newer_version_of_a_plugin_from_the_shelf() {
    let list = list(vec![row(LAB, "1.0.0")]);
    let reader = Reader::of(&list);
    let mut from_shelf = MarketplaceGet {
        version: "1.0.0".into(),
        permissions: LAB_PERMISSIONS.iter().map(|p| (*p).to_owned()).collect(),
        registry: None,
        terms: None,
        allow: false,
    };
    let shown = reader.item(LAB).await.unwrap();
    assert_eq!((shown.registry, shown.name.as_str()), (None, "The Lab"));
    let owner = PluginChangeHow::Owner;
    reader.market.get(LAB, &from_shelf, owner).await.unwrap();
    assert_eq!(reader.item(LAB).await.unwrap().state, MarketplaceState::Installed);

    list.set_entries(vec![row(LAB, "1.1.0")]);
    list.number(2);
    let shown = reader.item(LAB).await.unwrap();
    assert_eq!(
        (shown.state, shown.version.as_str()),
        (MarketplaceState::Update, "1.1.0")
    );
    assert_eq!((shown.registry.as_deref(), shown.gets.len()), (Some("wordperch"), 1));
    assert_eq!(reader.get(LAB, "1.1.0").await.unwrap().version, "1.1.0");
    let shown = reader.item(LAB).await.unwrap();
    assert_eq!(
        (shown.state, shown.version.as_str()),
        (MarketplaceState::Installed, "1.1.0")
    );
    from_shelf.allow = true;
    let back = reader.market.get(LAB, &from_shelf, owner).await;
    assert_eq!(code(back), "plugin_downgrade");

    reader.market.go_back(LAB).await.unwrap();
    let updates = reader.market.updates().await.unwrap();
    assert!(updates[0].rejected && !updates[0].automatic);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_installed_by_hand_is_never_replaced_from_the_list() {
    let list = list(vec![row(ELSE, "1.1.0")]);
    let reader = Reader::of(&list);
    wordperch_plugins::reviewed::set_developer(&reader.lab.store, true).unwrap();
    let mine = lab_with("1.0.0", ELSE, LAB_PERMISSIONS);
    reader.lab.host.install(mine).await.unwrap();
    assert_eq!(code(reader.get(ELSE, "1.1.0").await), "plugin_id_taken");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_list_nobody_or_somebody_else_signed_is_refused() {
    let list = list(vec![row(ELSE, "1.0.0")]);
    let reader = Reader::of(&list);
    for signing in [Signing::Unsigned, Signing::Foreign, Signing::Flipped, Signing::Another] {
        list.sign_catalog(signing);
        let why = "The registry's catalog isn't signed by a key you trust for it.";
        assert_eq!(reader.unread().await, [("WordPerch".into(), why.into())], "{signing:?}");
        assert!(reader.item(ELSE).await.is_none());
        assert_eq!(code(reader.get(ELSE, "1.0.0").await), "registry_unsigned");
    }
    list.sign_catalog(Signing::Registry);
    for signing in [Signing::Unsigned, Signing::Foreign] {
        let mut entry = row(ELSE, "1.0.0");
        entry.signing = signing;
        list.set_entries(vec![entry]);
        list.number(2);
        assert_eq!(code(reader.get(ELSE, "1.0.0").await), "package_unsigned", "{signing:?}");
    }
    assert!(reader.lab.host.plugin(ELSE).is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_older_list_is_refused() {
    let list = list(vec![row(ELSE, "1.1.0")]);
    let reader = Reader::of(&list);
    list.number(5);
    assert!(reader.item(ELSE).await.is_some());

    list.set_entries(vec![row(ELSE, "1.0.0")]);
    assert_eq!(
        code(reader.get(ELSE, "1.0.0").await),
        "registry_older",
        "the same number"
    );
    list.number(4);
    assert_eq!(code(reader.get(ELSE, "1.0.0").await), "registry_older");
    let why = "The list is older than the one this server already read.";
    assert_eq!(reader.unread().await, [("WordPerch".into(), why.into())]);
    list.set_catalog(Some(br#"{"plugins":[]}"#.to_vec()));
    assert_eq!(code(reader.get(ELSE, "1.0.0").await), "registry_older", "no number");
    list.set_catalog(None);
    list.number(6);
    assert_eq!(reader.get(ELSE, "1.0.0").await.unwrap().version, "1.0.0");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_blocked_version_is_refused_and_stops() {
    let list = list(vec![row(ELSE, "1.0.0")]);
    let reader = Reader::of(&list);
    reader.get(ELSE, "1.0.0").await.unwrap();
    block(&list, 2, &version(ELSE, "1.0.0"), Signing::Foreign);
    reader.market.refresh_blocks().await.unwrap();
    assert!(reader.lab.host.plugin(ELSE).is_some());
    block(&list, 2, &version(ELSE, "1.0.0"), Signing::Registry);
    reader.market.refresh_blocks().await.unwrap();
    assert!(reader.lab.host.plugin(ELSE).is_none());
    assert_eq!(reader.item(ELSE).await.unwrap().state, MarketplaceState::Blocked);
    assert_eq!(code(reader.get(ELSE, "1.0.0").await), "plugin_blocked");
    block(&list, 1, &serde_json::json!({}), Signing::Registry);
    reader.market.refresh_blocks().await.unwrap();
    assert_eq!(code(reader.get(ELSE, "1.0.0").await), "plugin_blocked", "an older list");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn when_github_does_not_answer_the_shelf_still_works() {
    let gone = list(Vec::new());
    let (address, key) = (gone.address(), gone.public_key());
    drop(gone);
    let reader = Reader::new(&address, &[&key]);
    let offers = reader.market.offers().await.unwrap();
    assert!(offers.offers.iter().any(|offer| offer.item.id == LAB));
    let why = "The registry didn't answer.";
    assert_eq!(reader.unread().await, [("WordPerch".into(), why.into())]);
    reader.market.refresh_blocks().await.unwrap();
    assert_eq!(code(reader.get(ELSE, "1.0.0").await), "registry_unreachable");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_list_is_read_again_only_after_a_while() {
    let list = list(vec![row(ELSE, "1.0.0")]);
    let reader = Reader::of(&list);
    reader.market.offers().await.unwrap();
    let asked = list.requests().len();
    reader.market.offers().await.unwrap();
    assert_eq!(list.requests().len(), asked);
    reader.later();
    reader.market.offers().await.unwrap();
    assert!(list.requests().len() > asked);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_redirect_to_another_host_is_refused() {
    let mut entry = row(ELSE, "1.0.0");
    entry.serving = Serving::Elsewhere;
    let list = list(vec![entry]);
    let reader = Reader::of(&list);
    assert_eq!(code(reader.get(ELSE, "1.0.0").await), "registry_moved");
    assert!(!list.requests().iter().any(|request| request.contains("/moved/")));
    let mut entry = row(ELSE, "1.0.0");
    entry.serving = Serving::Redirect;
    list.set_entries(vec![entry]);
    list.number(2);
    reader.get(ELSE, "1.0.0").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_spare_key_takes_over_from_a_stolen_one() {
    let (list, spare) = (list(vec![row(ELSE, "1.0.0")]), list(Vec::new()));
    let reader = Reader::new(&list.address(), &[&list.public_key(), &spare.public_key()]);
    let keys = |key: String| serde_json::json!({"keys": [{"id": key, "reason": "It was stolen."}]});
    list.number(i64::MAX);
    assert!(reader.item(ELSE).await.is_some());
    block(&list, i64::MAX, &keys(spare.key_id()), Signing::Registry);
    reader.market.refresh_blocks().await.unwrap();
    block(&list, i64::MAX, &version(LAB, "1.0.0"), Signing::Registry);
    reader.market.refresh_blocks().await.unwrap();
    assert_eq!(reader.item(LAB).await.unwrap().state, MarketplaceState::Blocked);

    list.sign_as(&spare);
    list.number(2);
    block(&list, 1, &keys(list.key_id()), Signing::Registry);
    reader.market.refresh_blocks().await.unwrap();
    assert_eq!(reader.item(LAB).await.unwrap().state, MarketplaceState::Get);
    assert_eq!(reader.item(ELSE).await.unwrap().state, MarketplaceState::Get);
    reader.get(ELSE, "1.0.0").await.unwrap();

    let thief = Registry::start(vec![row(ELSE, "1.1.0")]).unwrap();
    thief.sign_as(&list);
    thief.number(i64::MAX);
    block(&thief, i64::MAX, &serde_json::json!({}), Signing::Registry);
    let mut reader = reader;
    reader.upgraded(&thief.address(), &[&list.public_key(), &spare.public_key()]);
    reader.market.refresh_blocks().await.unwrap();
    assert_eq!(code(reader.get(ELSE, "1.1.0").await), "plugin_blocked");
    assert!(
        reader.lab.host.plugin(ELSE).is_some(),
        "what the spare signed keeps working"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_release_with_a_new_key_starts_its_own_numbers() {
    let (list, next) = (list(vec![row(ELSE, "1.0.0")]), list(Vec::new()));
    let mut reader = Reader::of(&list);
    list.number(900);
    block(&list, 900, &version(LAB, "1.0.0"), Signing::Registry);
    reader.get(ELSE, "1.0.0").await.unwrap();
    reader.market.refresh_blocks().await.unwrap();
    assert_eq!(reader.item(LAB).await.unwrap().state, MarketplaceState::Blocked);

    list.sign_as(&next);
    list.number(1);
    block(&list, 1, &serde_json::json!({}), Signing::Registry);
    reader.upgraded(&list.address(), &[&next.public_key()]);
    reader.market.refresh_blocks().await.unwrap();
    assert_eq!(reader.item(LAB).await.unwrap().state, MarketplaceState::Get);
    assert_eq!(reader.item(ELSE).await.unwrap().state, MarketplaceState::Installed);
}
