use rusqlite::params;
use wordperch_accounts::display::{self, Lending, Lent};
use wordperch_accounts::{Error, vault};
use wordperch_store::Store;

use super::{field, recorded_kavita_key, seed_kavita_readers, store};

const NOW: i64 = 3_000_000;
const SECRET: &str = "a-made-up-key-for-this-test";
const TVS: [(&str, &str, i64); 4] = [
    ("den", "reader-b", 1),
    ("attic", "reader-b", 0),
    ("hall", "reader-b", 2),
    ("other", "reader-c", 1),
];

fn home() -> (tempfile::TempDir, Store, wordperch_crypto::tink::Aead) {
    let (dir, store) = store();
    let (aead, entry) = recorded_kavita_key();
    assert!(!field(entry.get("context").unwrap(), "connection").is_empty());
    seed_kavita_readers(&store, &aead, &entry);
    store
        .write(|tx| {
            for (id, reader, own) in TVS {
                tx.execute(
                    "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at,own_ai)
                     VALUES(?1,?2,?1,CAST(?1 AS BLOB),?3,1,?4)",
                    params![id, reader, NOW + 1_000, own],
                )?;
            }
            Ok::<_, Error>(())
        })
        .unwrap();
    (dir, store, aead)
}

fn all(store: &Store) -> Vec<Lent> {
    TVS.iter()
        .map(|(id, ..)| {
            let lent = store.read(|db| display::lends_ai(db, id)).unwrap();
            lent.unwrap()
        })
        .collect()
}

fn lend(store: &Store, id: &str, on: bool, by_use: Option<bool>) -> Lent {
    let wish = Lending { on, by_use };
    store
        .write(|tx| display::lend_ai(tx, "reader-b", id, wish, NOW))
        .unwrap()
}

#[test]
fn a_first_key_takes_the_paid_account_from_tvs_in_the_same_transaction() {
    let (_dir, store, aead) = home();
    let before = all(&store);
    assert_eq!(before, [Lent::Everything, Lent::Nothing, Lent::Plans, Lent::Everything]);
    let undone = store.write(|tx| {
        vault::link(tx, &aead, "reader-b", vault::OPENROUTER, SECRET, NOW)?;
        Err::<(), _>(Error::Failure("invalid_credential"))
    });
    assert!(undone.is_err());
    assert_eq!(all(&store), before, "no key, so nothing moved");
    let link = |slot| {
        store
            .write(|tx| vault::link(tx, &aead, "reader-b", slot, SECRET, NOW))
            .unwrap()
    };
    link(vault::KAVITA);
    assert_eq!(all(&store), before, "a library key isn't an AI account");
    link(vault::OPENROUTER);
    let after = [Lent::Plans, Lent::Nothing, Lent::Plans, Lent::Everything];
    assert_eq!(all(&store), after);
    assert_eq!(lend(&store, "den", true, Some(true)), Lent::Everything);
    link(vault::OPENROUTER);
    link(vault::OPENAI);
    assert_eq!(all(&store).first(), Some(&Lent::Everything), "only the first one asks");
}

#[test]
fn a_wish_without_the_second_answer_never_adds_what_costs_money() {
    let (_dir, store, aead) = home();
    assert_eq!(
        lend(&store, "attic", true, None),
        Lent::Everything,
        "nothing to pay for"
    );
    assert_eq!(lend(&store, "attic", false, Some(true)), Lent::Nothing);
    store
        .write(|tx| vault::link(tx, &aead, "reader-b", vault::OPENROUTER, SECRET, NOW))
        .unwrap();
    assert_eq!(lend(&store, "attic", true, None), Lent::Plans);
    assert_eq!(lend(&store, "attic", true, Some(true)), Lent::Everything);
    assert_eq!(lend(&store, "attic", true, None), Lent::Everything, "it had the yes");
    assert_eq!(lend(&store, "attic", true, Some(false)), Lent::Plans);
}
