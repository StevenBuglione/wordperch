use std::path::Path;

use wordperch_folders_api::Files;
use wordperch_folders_api::adding::{Audience, Reason, State};

#[test]
fn the_words_kept_in_the_database_stay_the_same() {
    assert_eq!(
        [Audience::Everyone, Audience::Private].map(Audience::name),
        ["everyone", "private"]
    );
    assert_eq!(
        State::ALL.map(State::name),
        ["uploading", "checking", "added", "already_there", "failed"]
    );
    assert_eq!(
        Reason::ALL.map(Reason::name),
        [
            "unsupported",
            "protected",
            "damaged",
            "chapter_too_long",
            "empty",
            "changed",
            "no_space",
            "server"
        ]
    );
}

#[test]
fn a_job_reads_the_owners_folder_and_keeps_originals_in_the_servers_own() {
    let files = Files {
        root: "/books".into(),
        originals: "/server/originals".into(),
    };
    let job = files.job("shelf");
    assert_eq!(job.root, Path::new("/books"));
    assert_eq!(job.originals, Path::new("/server/originals"));
    assert_eq!(job.connection, "shelf");
}
