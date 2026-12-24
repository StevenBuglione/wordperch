use super::*;

struct Nowhere;

impl Db for Nowhere {
    type Conn = ();
    type Tx<'c> = ();
    type Store = ();
    type Error = ();
    type Failure = ();
}

#[test]
fn every_stored_word_is_read_back_as_what_wrote_it() {
    for audience in [Audience::Everyone, Audience::Private] {
        assert_eq!(Audience::named(audience.name()), Some(audience));
    }
    for state in State::ALL {
        assert_eq!(State::named(state.name()), Some(state));
    }
    for reason in Reason::ALL {
        assert_eq!(Reason::named(reason.name()), Some(reason));
    }
    assert_eq!(Audience::named("nobody"), None);
    assert_eq!(State::named("lost"), None);
    assert_eq!(Reason::named("bored"), None);
}

#[test]
fn only_what_can_change_by_itself_is_worth_a_retry() {
    let again: Vec<Reason> = Reason::ALL.into_iter().filter(|one| one.worth_a_retry()).collect();
    assert_eq!(again, [Reason::Changed, Reason::NoSpace, Reason::Server]);
}

#[test]
fn a_check_can_be_written_to_the_log_without_its_functions() {
    let check = Check::<'_, Nowhere> {
        sections: &["Novels".to_owned()],
        elsewhere: &|(), digest| Ok(Some(digest.to_owned())),
        library: &|(), audience| Ok(audience.name().to_owned()),
    };
    assert_eq!(format!("{check:?}"), "Check { sections: [\"Novels\"], .. }");
    assert_eq!((check.elsewhere)(&(), "abc"), Ok(Some("abc".to_owned())));
    assert_eq!((check.library)(&(), Audience::Private), Ok("private".to_owned()));
}
