use super::{Trip, Written, asked, newest, open};

const LEFT_OPEN: &str = "SELECT principal_id,provider,held FROM reader_ai_unresolved ORDER BY 1,2";

#[test]
fn an_ai_account_that_may_still_be_open_is_still_named_and_a_settled_one_is_not() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live"))
        .execute_batch(
            "DELETE FROM reader_ai_unresolved WHERE provider='codex';
             INSERT INTO reader_ai_unresolved VALUES('alice','claude','Claude','https://claude.ai/',1,1800000000)",
        )
        .unwrap();
    let brought = trip.back().writes.unwrap();
    assert_eq!(brought.left_out, Vec::<String>::new());
    assert_eq!(asked(&open(&trip.at("ready")), LEFT_OPEN), "alice|claude|1");
}

#[test]
fn a_version_that_cannot_warn_about_an_open_ai_account_says_so() {
    let trip = Trip::new(151, Written::Everything).upgraded();
    open(&trip.at("live"))
        .execute_batch("INSERT INTO reader_ai_unresolved VALUES('alice','claude','Claude',NULL,1,1800000000)")
        .unwrap();
    assert_eq!(
        trip.back().writes.unwrap().left_out,
        ["AI accounts that may still be open at their provider: this build has nowhere to keep them (1)"]
    );
}
