use wordperch_core::language::Language;
use wordperch_plugins::market::missing::after_restore;
use wordperch_plugins::{state, versions};

use super::moving::shown;
use super::*;

const NOWHERE: &str = "/nowhere/shelf";

fn empty() -> Shelf {
    Shelf::new(Some(NOWHERE.into()), &[])
}

async fn restored_without_packages(ids: &[&str]) -> Shop {
    let shop = Shop::new();
    for id in ids {
        let market = if *id == LAB {
            shop.stocked("1.0.0", LAB_PERMISSIONS)
        } else {
            shop.shipping()
        };
        market.get(id, &shown(&market, id).await, OWNER).await.unwrap();
        std::fs::remove_file(shop.lab.dir.path().join("plugins").join(format!("{id}.wasm"))).unwrap();
    }
    shop.lab.host.reconcile().await.unwrap();
    assert_eq!(shop.lab.host.list().unwrap(), []);
    shop
}

fn facts(item: &MarketplaceItem) -> (&str, MarketplaceState, Option<bool>) {
    (item.name.as_str(), item.state, item.missing)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_this_server_does_not_have_is_named_until_its_file_is_added() {
    let shop = restored_without_packages(&[KAVITA, LAB]).await;
    let found = after_restore(&shop.lab.store, &empty(), &[]).unwrap();
    assert_eq!(found.missing, [LAB, "Kavita"]);
    assert_eq!(found.come_back, Vec::<String>::new());

    let market = shop.market(Path::new(NOWHERE), &[]);
    assert_eq!(code(market.adopt_waiting().await), "shelf_unavailable");
    assert_eq!(
        code(market.adopt_waiting().await),
        "shelf_unavailable",
        "each start tries again"
    );
    let kavita = item(&market, KAVITA).await;
    assert_eq!(facts(&kavita), ("Kavita", MarketplaceState::Unavailable, Some(true)));
    assert_eq!(facts(&item(&market, LAB).await).2, Some(true));
    assert!(kavita.problem.unwrap().contains("Its settings are still here"));
    let need = market.need(KAVITA, Language::English).unwrap().unwrap();
    assert_eq!((need.name.as_str(), need.state), ("Kavita", MarketplaceState::Get));
    assert!(need.problem.is_some());

    let package = std::fs::read(repository().join("wordperch-kavita.wasm")).unwrap();
    shop.lab.host.install(package.into()).await.unwrap();
    assert_eq!(item(&market, KAVITA).await.missing, None);
    assert_eq!(item(&market, LAB).await.missing, Some(true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_plugin_can_be_let_go_with_or_without_its_settings() {
    let shop = restored_without_packages(&[KAVITA, VOICE_SERVICE]).await;
    versions::note_restore(&shop.lab.store).unwrap();
    let market = shop.market(Path::new(NOWHERE), &[]);
    assert_eq!(code(market.adopt_waiting().await), "shelf_unavailable");
    market.forget_missing(KAVITA, true).unwrap();
    market.forget_missing(VOICE_SERVICE, false).unwrap();
    assert_eq!(market.offers(Language::English).await.unwrap().offers.len(), 0);
    let record = |id| state::record(&shop.lab.store, id).unwrap();
    assert_eq!(record(KAVITA).map(|record| record.enabled), Some(false));
    assert_eq!(record(VOICE_SERVICE), None);
    versions::note_restore(&shop.lab.store).unwrap();
    assert_eq!(shop.shipping().adopt_waiting().await.unwrap(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_that_comes_back_on_the_shelf_is_offered_and_put_back() {
    let shop = restored_without_packages(&[KAVITA]).await;
    let found = after_restore(&shop.lab.store, &Shelf::new(Some(repository()), &[]), &[VOICE_SERVICE]).unwrap();
    assert_eq!(found.come_back, ["Kavita", "Your own voice service"]);
    assert_eq!(found.missing, Vec::<String>::new());
    let gone = shop.market(Path::new(NOWHERE), &[]);
    assert_eq!(code(gone.adopt_waiting().await), "shelf_unavailable");

    let market = shop.shipping();
    let offered = item(&market, KAVITA).await;
    assert_eq!(facts(&offered), ("Kavita", MarketplaceState::Get, Some(true)));
    assert!(offered.problem.unwrap().contains("It isn't on this server now"));
    assert_eq!(market.adopt_waiting().await.unwrap(), [KAVITA]);
    assert_eq!(item(&market, KAVITA).await.missing, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_plugin_a_copy_was_fetched_with_stays_after_an_older_backup() {
    let shop = Shop::new();
    let market = shop.shipping();
    market
        .get(S3_STORAGE, &shown(&market, S3_STORAGE).await, OWNER)
        .await
        .unwrap();
    let older = |tx: &rusqlite::Transaction<'_>| -> wordperch_store::Result<()> {
        tx.execute("DELETE FROM plugin_installation", [])?;
        Ok(())
    };
    shop.lab.store.write(older).unwrap();
    versions::note_restore(&shop.lab.store).unwrap();
    shop.lab.host.reconcile().await.unwrap();
    market.settle(&[(S3_STORAGE, false)]).unwrap();
    assert_eq!(market.adopt_waiting().await.unwrap(), [S3_STORAGE]);
    assert_eq!(market.need(S3_STORAGE, Language::English).unwrap(), None);
}
