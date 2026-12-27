use std::sync::Arc;
use wordperch_core::language::Language;

use wordperch_contract::types::PluginPullAccess;
use wordperch_crypto::tink::Keyset;
use wordperch_plugins::registry::Registries;

use super::{FakeHost, KEY, NOW, database, input, refused};

#[tokio::test]
async fn access_is_mandatory_after_revocation_and_cannot_be_transplanted_to_a_different_source() {
    let directory = tempfile::tempdir().unwrap();
    let store = database(&directory);
    let key = Arc::new(Keyset::generate().unwrap().aead().unwrap());
    let locked = Registries::new(Arc::clone(&store)).unwrap().with_clock(|| NOW);
    let mut source = input("School", "127.0.0.1:9/school/catalog", &[KEY]);
    let grant = PluginPullAccess {
        username: Some("reader".into()),
        path: "school".into(),
        secret: "test-only-credential".into(),
        ca: None,
        expires_at: Some(NOW + 1),
    };
    source.access = Some(grant.clone());
    assert_eq!(refused(locked.add(&source)).0, "registry_locked");
    assert_eq!(locked.registries().unwrap().registries.len(), 0);
    let open = locked.clone().with_owner_key(Arc::new(move || Some(Arc::clone(&key))));
    let id = open.add(&source).unwrap().id;
    let host = FakeHost::default();
    assert_eq!(
        refused(locked.listing(&id, &host, Language::English).await).0,
        "registry_locked"
    );
    let expired = open.clone().with_clock(|| NOW + 1);
    assert_eq!(
        refused(expired.listing(&id, &host, Language::English).await).0,
        "registry_access_required"
    );
    let mut invalid = grant.clone();
    invalid.path = "unrelated".into();
    assert_eq!(
        refused(open.change_access(&id, Some(&invalid))).0,
        "registry_access_required"
    );
    open.change_access(&id, None).unwrap();
    assert_eq!(
        refused(open.listing(&id, &host, Language::English).await).0,
        "registry_access_required"
    );
    open.change_access(&id, Some(&grant)).unwrap();
    store
        .write(|db| {
            db.execute("UPDATE plugin_registry SET url='127.0.0.1:9/school/other'", [])
                .map_err(wordperch_store::StoreError::from)
        })
        .unwrap();
    assert_eq!(
        refused(open.listing(&id, &host, Language::English).await).0,
        "registry_locked"
    );
    assert!(open.remove(&id).unwrap());
    let db = wordperch_store::Connection::open(directory.path().join(wordperch_store::DATABASE_FILE)).unwrap();
    let rows: i64 = db
        .query_row("SELECT COUNT(*) FROM server_secret", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 0);
}
