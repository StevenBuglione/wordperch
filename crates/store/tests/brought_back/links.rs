use super::{Trip, Written, asked, newest, open};

const LINK: &str = "SELECT coalesce(removed_at,0),why||quote||other_quote FROM notebook_pair WHERE id='pair-1'";

#[test]
fn a_link_between_two_books_removed_since_stays_removed_without_its_words() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    assert!(asked(&live, LINK).starts_with("0|Both are about"));
    live.execute_batch("UPDATE notebook_pair SET removed_at=1700009000000,why='',quote='',other_quote=''")
        .unwrap();
    trip.back();
    assert_eq!(asked(&open(&trip.at("ready")), LINK), "1700009000000|");
}
