use std::collections::{HashMap, HashSet};
use std::fmt::Debug;

use wordperch_core::db::Db;

use super::{
    BOOK, DIGEST, EDITION, FIRST, MISSING, NOW, OTHER, PRIOR_EDITION, READER, SECOND, SECOND_BOOK, held, refused,
};
use crate::export::{Export, Options};
use crate::forget::Forget;
use crate::music::{BookMusic, Choice, Kind, Part};
use crate::prepared::Prepared;
use crate::restore::{Here, Restore};

fn album(title: &str) -> Choice {
    Choice {
        kind: Kind::Album,
        source: "server".to_owned(),
        item: format!("a-{title}"),
        title: title.to_owned(),
    }
}

fn chapters<'a>(edition: &'a str, hrefs: &'a [String]) -> Part<'a> {
    Part::Chapters { edition, hrefs }
}

fn hrefs(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

pub fn silence_is_a_choice_and_nothing_chosen_is_not<D, R>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    R: BookMusic<D>,
{
    let chosen = |reader: &str| held("chosen", R::chosen(db, reader, BOOK, Some(EDITION)));
    let choose =
        |part: Part<'_>, choice: Option<&Choice>, now| held("choose", R::choose(db, READER, BOOK, part, choice, now));
    assert_eq!(chosen(READER)?.at(FIRST), None);
    let (harbour, fog) = (album("Harbour"), album("Fog"));
    choose(Part::Book, Some(&harbour), NOW)?;
    choose(chapters(EDITION, &hrefs(&[SECOND])), Some(&Choice::silence()), NOW)?;
    let now = chosen(READER)?;
    assert_eq!(
        (now.at(FIRST), now.at(SECOND)),
        (Some(&harbour), Some(&Choice::silence()))
    );
    assert!(!now.on, "choosing music does not start it");
    choose(chapters(EDITION, &hrefs(&[FIRST, SECOND])), Some(&fog), NOW + 1)?;
    assert_eq!(
        chosen(READER)?.chapters,
        [(FIRST.to_owned(), fog.clone()), (SECOND.to_owned(), fog)]
    );
    choose(chapters(EDITION, &hrefs(&[FIRST])), None, NOW + 2)?;
    assert_eq!(chosen(READER)?.at(FIRST), Some(&harbour));
    choose(Part::Book, None, NOW + 3)?;
    assert_eq!(chosen(READER)?.at(FIRST), None);
    held("switch on", R::switch(db, READER, BOOK, true, NOW))?;
    assert!(chosen(READER)?.on);
    held("switch off", R::switch(db, READER, BOOK, false, NOW + 1))?;
    assert!(!chosen(READER)?.on);
    let theirs = chosen(OTHER)?;
    assert_eq!((theirs.on, theirs.book, theirs.chapters.len()), (false, None, 0));
    for (edition, href) in [(EDITION, MISSING), ("nowhere", FIRST), (EDITION, "")] {
        let refusal = R::choose(db, READER, BOOK, chapters(edition, &hrefs(&[href])), None, NOW);
        refused("choose for no chapter", refusal, "invalid_music_choice")?;
    }
    let elsewhere = R::choose(db, READER, SECOND_BOOK, chapters(EDITION, &hrefs(&[FIRST])), None, NOW);
    refused("choose for another book's chapter", elsewhere, "invalid_music_choice")?;
    let halfway = Choice {
        item: String::new(),
        ..harbour
    };
    let refusal = R::choose(db, READER, BOOK, Part::Book, Some(&halfway), NOW);
    refused("choose half an album", refusal, "invalid_music_choice")
}

pub fn chapter_music_follows_a_changed_edition<D, R>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    R: BookMusic<D> + Prepared<D>,
{
    let former = "former-lantern";
    let (harbour, fog) = (album("Harbour"), album("Fog"));
    let first = hrefs(&[FIRST]);
    held(
        "choose",
        R::choose(db, READER, former, chapters(PRIOR_EDITION, &first), Some(&fog), NOW),
    )?;
    held("choose", R::choose(db, READER, former, Part::Book, Some(&harbour), NOW))?;
    held("switch", R::switch(db, READER, former, true, NOW))?;
    held("open", R::carry_over(db, READER, BOOK, EDITION, NOW, true))?;
    assert!(
        !held("settled", R::settled(db, READER, BOOK, EDITION))?,
        "music is still with the former edition"
    );
    held("carry", R::carry_places(db, READER, BOOK, EDITION))?;
    let chosen = held("chosen", R::chosen(db, READER, BOOK, Some(EDITION)))?;
    assert!(chosen.on);
    assert_eq!((chosen.at(FIRST), chosen.at(SECOND)), (Some(&fog), Some(&harbour)));
    held("choose", R::choose(db, READER, BOOK, Part::Book, None, NOW + 1))?;
    let cleared = held("chosen", R::chosen(db, READER, BOOK, Some(EDITION)))?;
    assert_eq!(cleared.book, None, "an older copy's choice does not come back");
    Ok(())
}

pub fn chosen_music_is_exported_restored_and_forgotten<D, R>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    D::Error: Debug,
    R: BookMusic<D> + Export<D> + Restore<D> + Forget<D>,
{
    let harbour = album("Harbour");
    let second = hrefs(&[SECOND]);
    held("choose", R::choose(db, READER, BOOK, Part::Book, Some(&harbour), NOW))?;
    let silence = Choice::silence();
    held(
        "choose",
        R::choose(db, READER, BOOK, chapters(EDITION, &second), Some(&silence), NOW),
    )?;
    held("switch", R::switch(db, READER, BOOK, true, NOW))?;
    let options = Options {
        format: "json".to_owned(),
        ..Options::default()
    };
    let file = held(
        "export",
        R::export(db, READER, "Ada", NOW, &options, crate::export::Others::default()),
    )?;
    let archive = held("parse", R::parse(&String::from_utf8_lossy(&file.bytes)))?;
    assert_eq!((archive.music.len(), archive.books()), (2, vec![BOOK.to_owned()]));
    let visible: HashSet<String> = [BOOK.to_owned()].into();
    let editions = HashMap::from([(BOOK.to_owned(), (EDITION.to_owned(), DIGEST.to_owned()))]);
    let here = Here {
        visible: &visible,
        editions: &editions,
    };
    let report = held("restore", R::restore(db, OTHER, &archive, &here, NOW))?;
    assert_eq!((report.music, report.already_here), (2, 0));
    let theirs = held("chosen", R::chosen(db, OTHER, BOOK, Some(EDITION)))?;
    assert_eq!((theirs.at(FIRST), theirs.at(SECOND)), (Some(&harbour), Some(&silence)));
    assert!(!theirs.on, "a restored export never switches music on");
    assert_eq!(
        held("again", R::restore(db, OTHER, &archive, &here, NOW))?.already_here,
        2
    );
    held("forget", R::forget_book(db, READER, BOOK))?;
    let gone = held("chosen", R::chosen(db, READER, BOOK, Some(EDITION)))?;
    assert_eq!((gone.on, gone.at(FIRST), gone.at(SECOND)), (false, None, None));
    held("delete the profile", R::delete_profile(db, OTHER))?;
    let gone = held("chosen", R::chosen(db, OTHER, BOOK, Some(EDITION)))?;
    assert_eq!((gone.at(FIRST), gone.at(SECOND)), (None, None));
    Ok(())
}
