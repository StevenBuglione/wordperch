use std::collections::BTreeSet;
use std::path::Path;

use wordperch_folders_api::Files;
use wordperch_folders_api::adding::{Audience, Reason, State};

#[test]
fn an_audience_is_read_back_as_it_was_written_and_never_guessed() {
    assert_eq!(Audience::Everyone.name(), "everyone");
    assert_eq!(Audience::Private.name(), "private");
    for audience in [Audience::Everyone, Audience::Private] {
        assert_eq!(Audience::named(audience.name()), Some(audience));
    }
    for unknown in ["", "Everyone", "public"] {
        assert_eq!(Audience::named(unknown), None, "{unknown}");
    }
}

#[test]
fn every_state_of_an_added_file_is_read_back_as_it_was_written() {
    let names = State::ALL.map(State::name);
    assert_eq!(names, ["uploading", "checking", "added", "already_there", "failed"]);
    assert_eq!(names.map(State::named), State::ALL.map(Some));
    assert_eq!(State::named("done"), None);
}

#[test]
fn a_file_is_tried_again_only_when_that_could_help() {
    let names = Reason::ALL.map(Reason::name);
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), Reason::ALL.len());
    assert_eq!(names.map(Reason::named), Reason::ALL.map(Some));
    assert_eq!(Reason::named("unknown"), None);
    let again = Reason::ALL.into_iter().filter(|reason| reason.worth_a_retry());
    assert_eq!(
        again.collect::<Vec<_>>(),
        [Reason::Changed, Reason::NoSpace, Reason::Server]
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
