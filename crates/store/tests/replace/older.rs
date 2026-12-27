use wordperch_store::replace::{Access, prepare_return};
use wordperch_store::{Migrator, migrations};

use super::admitted::{EVERYBODY, given};
use super::closed::OPEN;
use super::links::REMOVED;
use super::*;

const FIRST_WITH_AN_ADMIN: usize = 95;

#[test]
fn every_older_database_can_be_returned_to() {
    let (first, later) = migrations().split_at(FIRST_WITH_AN_ADMIN);
    let install = Install::new();
    given(&install, EVERYBODY);
    install.sql(OPEN);
    install.sql(REMOVED);
    install.sql("INSERT INTO watch_off_tv VALUES('ann','film')");
    let old = install.root.join("old");
    fs::create_dir(&old).unwrap();
    let to = |version| {
        Migrator::new(&old, &install.assets()).target(version).run().unwrap();
    };
    to(&first.last().unwrap().version);
    Connection::open(old.join(DATABASE_FILE))
        .unwrap()
        .execute_batch(
            "INSERT INTO library_connection(id, generation, base_url) VALUES('c1',1,'https://fixture.example');
             INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
               VALUES('ann','c1','1','Ann',x'01',1);",
        )
        .unwrap();
    let mut refused = Vec::new();
    for migration in later {
        let version = migration.version.to_string();
        let backup = install.root.join(format!("backup-{version}"));
        let store = Store::open(old.join(DATABASE_FILE)).unwrap();
        snapshot::write(&store, &backup, None, &mut |_, _| true, &|| {
            "2026-12-20T03:00:00Z".to_owned()
        })
        .unwrap();
        drop(store);
        for access in [Access::AsBackedUp, Access::AsToday] {
            let ready = install.root.join(format!("ready-{version}-{access:?}"));
            if let Err(error) = prepare_return(&install.state(), &install.assets(), &backup, &ready, access) {
                refused.push(format!("before V{version}, {access:?}: {error}"));
            }
        }
        to(&migration.version);
    }
    assert_eq!(refused, Vec::<String>::new());
}
