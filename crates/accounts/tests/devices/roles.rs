use wordperch_accounts::admin_trust::{self, Decision, Proof};
use wordperch_accounts::{Error, local, owner, reader};
use wordperch_permissions_api::Role;
use wordperch_store::Store;

use super::admin::{confirmed, owner_signs_in};
use super::{NOW, PASSWORD, arrived, count, enrolled, store};

struct Household {
    _dir: tempfile::TempDir,
    store: Store,
    owner: String,
    ada: String,
    adas: String,
    secret: String,
    bob: String,
    bobs: String,
}

fn household() -> Household {
    let (dir, store) = store();
    let owner = owner_signs_in(&store, false);
    let (ada, _) = enrolled(&store, "ada");
    let adas = arrived(&store, &ada, "phone", "Ada\u{2019}s iPhone").principal;
    let (bob, _) = enrolled(&store, "bob");
    let bobs = arrived(&store, &bob, "phone", "Bob\u{2019}s phone").principal;
    let secret = store
        .write(|tx| admin_trust::link(tx, Some(&owner), Some(&ada), &confirmed(&adas, &ada), true, NOW))
        .unwrap()
        .unwrap();
    Household {
        _dir: dir,
        store,
        owner,
        ada,
        adas,
        secret,
        bob,
        bobs,
    }
}

impl Household {
    fn role(&self, who: &str, role: Role) -> Result<(), &'static str> {
        self.store
            .write(|tx| admin_trust::change_role(tx, who, role, NOW))
            .map_err(|error| match error {
                Error::Failure(code) => code,
                other @ (Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_)) => {
                    unreachable!("{other:?}")
                }
            })
    }

    fn admins(&self) -> Vec<String> {
        let mut admins = self.store.read(admin_trust::linked_accounts).unwrap();
        admins.sort();
        admins
    }

    fn bob_opens(&self) -> String {
        let asked = self
            .store
            .write(|tx| admin_trust::ask(tx, Some(&self.bob), NOW))
            .unwrap();
        let waiting = self
            .store
            .read(|db| admin_trust::waiting(db, Some(&self.ada), NOW))
            .unwrap();
        assert_eq!(
            waiting.iter().map(|w| w.account.as_str()).collect::<Vec<_>>(),
            ["bob"],
            "the one who answers sees whose phone it is"
        );
        let approve = Decision::Approve(Proof::DeviceSecret(&self.secret));
        admin_trust::decide(&self.store, Some(&self.ada), &asked.id, approve, NOW).unwrap();
        self.store
            .write(|tx| admin_trust::finish(tx, Some(&self.bob), &asked.id, false, NOW))
            .unwrap();
        self.open(&self.bob, Proof::Password(PASSWORD)).unwrap()
    }

    fn open(&self, token: &str, proof: Proof<'_>) -> Result<String, Error> {
        admin_trust::open(&self.store, Some(token), proof, false, NOW).map(|opened| opened.session)
    }

    fn administers(&self, session: &str) -> bool {
        self.store
            .read(|db| owner::for_session(db, Some(session), NOW))
            .unwrap()
            .is_some()
    }
}

#[test]
fn a_second_admin_opens_administration_once_another_admin_approves_their_phone() {
    let home = household();
    home.role(&home.bobs, Role::Admin).unwrap();
    let mut both = vec![home.adas.clone(), home.bobs.clone()];
    both.sort();
    assert_eq!(home.admins(), both);
    assert!(
        home.open(&home.bob, Proof::Password(PASSWORD)).is_err(),
        "the role alone opens nothing"
    );
    let opened = home.bob_opens();
    assert!(home.administers(&opened));
}

#[test]
fn changing_one_admin_leaves_the_others_trust_alone() {
    let home = household();
    home.role(&home.bobs, Role::Admin).unwrap();
    let bobs = home.bob_opens();
    let adas = home.open(&home.ada, Proof::DeviceSecret(&home.secret)).unwrap();
    assert_eq!(count(&home.store, "SELECT count(*) FROM admin_trusted_device"), 2);
    home.role(&home.bobs, Role::Reader).unwrap();
    assert_eq!(home.admins(), std::slice::from_ref(&home.adas));
    assert!(!home.administers(&bobs), "what they had open closes at once");
    assert!(home.administers(&adas));
    assert_eq!(count(&home.store, "SELECT count(*) FROM admin_trusted_device"), 1);
    home.open(&home.ada, Proof::DeviceSecret(&home.secret)).unwrap();
    assert!(
        home.store.read(|db| local::profile(db, Some(&home.bob), NOW)).is_ok(),
        "they go on reading"
    );
    home.role(&home.bobs, Role::Admin).unwrap();
    assert!(
        home.open(&home.bob, Proof::Password(PASSWORD)).is_err(),
        "an earlier approval doesn't come back with the role"
    );
}

#[test]
fn the_last_admin_who_can_sign_in_stays_an_admin() {
    let home = household();
    assert_eq!(home.role(&home.adas, Role::Reader), Err("last_admin"));
    let alone = home
        .store
        .write(|tx| admin_trust::step_down(tx, Some(&home.ada), false, NOW));
    assert!(matches!(alone, Err(Error::Failure("last_admin"))));
    let leaves = |who: &str| home.store.read(|db| admin_trust::may_leave(db, who)).is_ok();
    assert_eq!((leaves(&home.adas), leaves(&home.bobs)), (false, true));
    home.role(&home.bobs, Role::Admin).unwrap();
    home.store
        .write(|tx| {
            tx.execute("DELETE FROM reader_account WHERE principal_id=?", [&home.bobs])?;
            tx.execute("UPDATE library_reader SET active=0 WHERE id=?", [&home.bobs])?;
            Ok::<_, Error>(())
        })
        .unwrap();
    assert_eq!(
        home.role(&home.adas, Role::Reader),
        Err("last_admin"),
        "an admin who can't sign in doesn't count"
    );
    home.role(&home.bobs, Role::Reader).unwrap();
    assert_eq!(home.role(&home.bobs, Role::Admin), Err("role_needs_sign_in"));
    assert_eq!(home.role("nobody", Role::Admin), Err("provider_reader_not_found"));
    assert_eq!(home.admins(), std::slice::from_ref(&home.adas));
}

#[test]
fn an_admin_steps_down_once_another_can_take_over() {
    let home = household();
    home.role(&home.bobs, Role::Admin).unwrap();
    home.store
        .write(|tx| admin_trust::step_down(tx, Some(&home.ada), false, NOW))
        .unwrap();
    assert_eq!(home.admins(), std::slice::from_ref(&home.bobs));
    let again = home
        .store
        .write(|tx| admin_trust::step_down(tx, Some(&home.ada), false, NOW));
    assert!(matches!(again, Err(Error::Failure("permission_denied"))));
}

#[test]
fn an_admin_sees_and_removes_only_their_own_trusted_devices() {
    let home = household();
    home.role(&home.bobs, Role::Admin).unwrap();
    home.bob_opens();
    let trusted = |token: &str| {
        home.store
            .read(|db| admin_trust::trusted(db, Some(token), NOW))
            .unwrap()
    };
    let (adas, bobs) = (trusted(&home.ada), trusted(&home.bob));
    assert_eq!((adas.len(), bobs.len()), (1, 1));
    let device = &adas.first().unwrap().id;
    let others = home
        .store
        .write(|tx| admin_trust::distrust(tx, Some(&home.bob), device, NOW));
    assert!(matches!(others, Err(Error::Failure("device_not_found"))));
    home.store
        .write(|tx| admin_trust::distrust(tx, Some(&home.ada), device, NOW))
        .unwrap();
    assert_eq!((trusted(&home.ada).len(), trusted(&home.bob).len()), (0, 1));
}

#[test]
fn a_new_password_needs_a_name_once_there_are_two_admins() {
    let home = household();
    let resettable = |name: Option<&str>| home.store.read(|db| local::resettable(db, name)).unwrap();
    assert_eq!(resettable(None).as_deref(), Some("ada"));
    home.role(&home.bobs, Role::Admin).unwrap();
    assert_eq!(resettable(None), None);
    assert_eq!(resettable(Some("bob")).as_deref(), Some("bob"));
}

#[test]
fn the_server_computers_code_starts_over_with_no_admin() {
    let home = household();
    home.role(&home.bobs, Role::Admin).unwrap();
    owner_signs_in(&home.store, true);
    assert_eq!(home.admins(), Vec::<String>::new());
    assert_eq!(count(&home.store, "SELECT count(*) FROM admin_trusted_device"), 0);
    assert!(!home.administers(&home.owner));
    home.store.write(|tx| reader::sign_out(tx, &home.bob)).unwrap();
}
