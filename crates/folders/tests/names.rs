use wordperch_folders_api::adding::{Audience, Reason, State};
use wordperch_folders_api::audio::{is_audio, is_cover, is_protected};

#[test]
fn a_files_name_says_whether_it_is_audio() {
    for name in [
        "Tide/1.mp3",
        "Tide.M4B",
        "a.m4a",
        "a.flac",
        "a.ogg",
        "a.oga",
        "a.opus",
        "a.wav",
    ] {
        assert!(is_audio(name) && !is_protected(name), "{name}");
    }
    for name in ["Bought.aax", "Bought.AA", "Bought.aaxc"] {
        assert!(is_audio(name) && is_protected(name), "{name}");
    }
    for name in ["Tide.epub", "mp3", "Tide.mp3.part", ""] {
        assert!(!is_audio(name) && !is_protected(name), "{name}");
    }
}

#[test]
fn only_a_picture_named_as_a_cover_is_one() {
    for name in ["cover.jpg", "Folder.JPEG", "front.png", "poster.webp"] {
        assert!(is_cover(name), "{name}");
    }
    for name in ["cover", "cover.gif", "map.jpg", "discover.jpg"] {
        assert!(!is_cover(name), "{name}");
    }
}

#[test]
fn every_stored_word_reads_back() {
    for audience in [Audience::Everyone, Audience::Private] {
        assert_eq!(Audience::named(audience.name()), Some(audience));
    }
    for state in State::ALL {
        assert_eq!(State::named(state.name()), Some(state));
    }
    for reason in Reason::ALL {
        assert_eq!(Reason::named(reason.name()), Some(reason));
    }
    let retried = Reason::ALL.into_iter().filter(|reason| reason.worth_a_retry());
    assert_eq!(retried.count(), 3);
}
