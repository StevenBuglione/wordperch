use wordperch_helpers_api::{Edit, Helpers as _, Refused, State};

use crate::{FRIDAY_NOON, Kept, PICK, books, fresh, keep, picked, press, settle};

#[test]
fn nobody_else_sees_or_touches_it() {
    let db = fresh();
    let mut pick = keep(&db, "alice", PICK);
    settle(&db, &pick, &press("one"), picked("b1"), FRIDAY_NOON).unwrap();
    assert_eq!(Kept::list(&db, "bob").unwrap().len(), 0);
    assert_eq!(Kept::runs(&db, "bob", &pick.id).unwrap().len(), 0);
    assert_eq!(Kept::versions(&db, "bob", &pick.id).unwrap().len(), 0);
    assert_eq!(Kept::archive(&db, "bob").unwrap().len(), 0);
    let edit = Kept::edit(&db, "bob", &pick.id, Edit::OnTv(true), FRIDAY_NOON).unwrap();
    assert_eq!(edit, Err(Refused::Gone));
    "bob".clone_into(&mut pick.principal);
    assert_eq!(
        settle(&db, &pick, &press("two"), picked("b2"), FRIDAY_NOON),
        Err(Refused::Gone)
    );
}

#[test]
fn it_goes_when_its_reader_goes() {
    let db = fresh();
    let pick = keep(&db, "alice", PICK);
    settle(&db, &pick, &press("one"), picked("b1"), FRIDAY_NOON).unwrap();
    Kept::close_offer(&db, "alice", FRIDAY_NOON).unwrap();
    assert!(Kept::reader(&db, "alice").unwrap().offer_closed);
    db.execute("DELETE FROM library_reader WHERE id='alice'", []).unwrap();
    for table in [
        "helper",
        "helper_version",
        "helper_due",
        "helper_row",
        "helper_run",
        "helper_run_row",
        "helper_run_shelf",
    ] {
        let left: i64 = db
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0, "{table}");
    }
}

#[test]
fn it_moves_to_another_server_with_its_lists_and_without_its_history() {
    let (old, new) = (fresh(), fresh());
    let pick = keep(&old, "alice", PICK);
    settle(&old, &pick, &press("one"), picked("b1"), FRIDAY_NOON).unwrap();
    let edit = |edit| Kept::edit(&old, "alice", &pick.id, edit, FRIDAY_NOON).unwrap().unwrap();
    edit(Edit::OnTv(true));
    edit(Edit::State(State::Paused));
    let mut archived = Kept::archive(&old, "alice").unwrap();
    assert_eq!(Kept::restore(&new, "bob", &archived, FRIDAY_NOON).unwrap(), 1);
    assert_eq!(Kept::restore(&new, "bob", &archived, FRIDAY_NOON).unwrap(), 0);
    let restored = Kept::list(&new, "bob").unwrap().remove(0);
    assert_eq!(
        (restored.state, restored.on_tv, restored.name.as_str()),
        (State::Paused, true, "Sunday pick")
    );
    assert_eq!(books(&new, &restored), ["b1"]);
    assert_eq!(Kept::runs(&new, "bob", &restored.id).unwrap().len(), 0);
    "{}".clone_into(&mut archived[0].file);
    assert_eq!(Kept::restore(&new, "alice", &archived, FRIDAY_NOON).unwrap(), 0);
}
