use wordperch_kavita::Kavita;
use wordperch_kavita_api::{is_key, kavita_contract};

kavita_contract!(Kavita, tempfile::tempdir().expect("a temporary folder"));

#[test]
fn a_key_is_eight_to_a_hundred_and_twenty_eight_url_safe_characters() {
    for key in ["abcdefgh", "abcd-EFG.h~_1", "synthetic-key-0001", &"k".repeat(128)] {
        assert!(is_key(key), "{key:?}");
    }
    for key in [
        "",
        "short",
        "abcdefg",
        "has space in it",
        "slash/in/the/key",
        "plus+sign+key",
        "ümlaut-key",
        &"k".repeat(129),
    ] {
        assert!(!is_key(key), "{key:?}");
    }
}
