use wordperch_library_api::people::{PortraitFiles as _, SourceCredit, SourceSaid, SourceText};

use super::*;

const HER: Person<'_> = Person {
    connection: "member-a",
    id: "7",
};

fn library() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    wordperch_store::migrate(dir.path(), &dir.path().join("assets")).unwrap();
    let db = Connection::open(dir.path().join(wordperch_store::DATABASE_FILE)).unwrap();
    db.execute_batch(
        "INSERT INTO library_connection(id, generation, base_url)
         VALUES('kavita',1,'https://a.test'),('member-a',2,'https://b.test');
         INSERT INTO library_member(connection_id, key, name, provider, position, owner_link, added_at)
         VALUES('member-a','a','Attic','kavita',1,x'00',1);",
    )
    .unwrap();
    (dir, db)
}

fn said(id: &str, biography: Option<&str>, has_portrait: bool) -> PersonDetail {
    PersonDetail {
        id: id.to_owned(),
        biography: biography.map(str::to_owned),
        has_portrait,
    }
}

fn picture(version: &str) -> Picture {
    Picture {
        version: version.to_owned(),
        width: 1200,
        height: 1500,
        small: format!("small {version}").into_bytes(),
        large: format!("large {version}").into_bytes(),
    }
}

fn from_a_source(db: &Connection, origin: &str, field: &str, text: Option<&str>, version: Option<&str>) {
    db.execute(
        "INSERT INTO person_detail(connection_id, person_id, field, origin, outcome, text, version, width, height,
            born, source_name, licence, checked_at)
         VALUES('member-a','7',?,?,'value',?,?,CASE WHEN ?4 IS NOT NULL THEN 9 END,CASE WHEN ?4 IS NOT NULL THEN 9 END,
            CASE WHEN ?1='years' THEN 1775 END,'Example source','CC0',1)",
        params![field, origin, text, version],
    )
    .unwrap();
}

fn shown_text(db: &Connection) -> Option<String> {
    details(db, HER, "en").unwrap().biography.map(|b| b.text)
}

#[test]
fn an_admin_comes_first_then_the_library_then_the_sources() {
    let (_dir, db) = library();
    assert_eq!(details(&db, HER, "en").unwrap(), Details::default());
    from_a_source(&db, "source:b", "biography", Some("From b"), None);
    from_a_source(&db, "source:a", "biography", Some("From a"), None);
    from_a_source(&db, "source:a", "years", None, None);
    let found = details(&db, HER, "en").unwrap();
    let biography = found.biography.unwrap();
    assert_eq!(biography.text, "From a");
    assert_eq!(
        (biography.origin.kind, biography.origin.name.as_str()),
        (Kind::Source, "Example source")
    );
    assert_eq!(biography.origin.licence.as_deref(), Some("CC0"));
    assert_eq!(found.years.unwrap().born, Some(1775));

    library_said(&db, "member-a", &[said("7", Some("<p>From the library</p>"), false)], 2).unwrap();
    let biography = details(&db, HER, "en").unwrap().biography.unwrap();
    assert_eq!(
        (biography.text.as_str(), biography.origin.name.as_str()),
        ("From the library", "Attic")
    );

    choose_biography(&db, HER, "From an admin", Some("en"), 3).unwrap();
    library_said(&db, "member-a", &[said("7", Some("A newer text"), false)], 4).unwrap();
    let biography = details(&db, HER, "en").unwrap().biography.unwrap();
    assert_eq!(
        (biography.text.as_str(), biography.origin.kind),
        ("From an admin", Kind::Admin)
    );
    assert_eq!(biography.origin.name, "");

    show_found(&db, HER, Field::Biography).unwrap();
    assert_eq!(shown_text(&db).as_deref(), Some("A newer text"));
}

#[test]
fn what_an_admin_removed_stays_removed_and_the_other_parts_stay() {
    let (_dir, db) = library();
    library_said(&db, "member-a", &[said("7", Some("A text"), true)], 1).unwrap();
    keep_library_portrait(&db, HER, Some(&picture("aa")), 1).unwrap();
    show_nothing(&db, HER, Field::Portrait, 2).unwrap();
    keep_library_portrait(&db, HER, Some(&picture("bb")), 3).unwrap();
    from_a_source(&db, "source:a", "portrait", None, Some("cc"));
    let found = details(&db, HER, "en").unwrap();
    assert_eq!((found.portrait, found.biography.is_some()), (None, true));
    assert!(portraits(&db, &["member-a"]).unwrap().is_empty());
    show_found(&db, HER, Field::Portrait).unwrap();
    assert_eq!(details(&db, HER, "en").unwrap().portrait.unwrap().version, "bb");
}

#[test]
fn a_library_that_forgets_or_falls_silent_makes_way_for_the_next() {
    let (_dir, db) = library();
    from_a_source(&db, "source:a", "biography", Some("From a"), None);
    let mine = said("7", Some("Mine"), true);
    let other = said("8", Some("Another's"), true);
    library_said(&db, "member-a", &[mine, other], 1).unwrap();
    keep_library_portrait(&db, HER, Some(&picture("aa")), 1).unwrap();
    library_said(&db, "member-a", &[said("7", Some("  "), false)], 2).unwrap();
    let found = details(&db, HER, "en").unwrap();
    assert_eq!(
        (found.biography.unwrap().text.as_str(), found.portrait),
        ("From a", None)
    );
    let other = Person { id: "8", ..HER };
    assert_eq!(details(&db, other, "en").unwrap().biography.unwrap().text, "Another's");
    library_silent(&db, "member-a").unwrap();
    assert_eq!(details(&db, other, "en").unwrap(), Details::default());
    assert_eq!(shown_text(&db).as_deref(), Some("From a"));
}

#[test]
fn a_picture_that_cannot_be_used_is_remembered_and_never_shown() {
    let (_dir, db) = library();
    from_a_source(&db, "source:a", "portrait", None, Some("cc"));
    keep_library_portrait(&db, HER, None, 5).unwrap();
    let kept = library_portraits(&db, "member-a").unwrap();
    assert_eq!(
        kept.get("7").map(|k| (k.version.clone(), k.checked_at)),
        Some((None, 5))
    );
    assert_eq!(details(&db, HER, "en").unwrap().portrait.unwrap().version, "cc");
    let shown = portraits(&db, &["kavita", "member-a"]).unwrap();
    assert_eq!(
        shown.get(&("member-a".to_owned(), "7".to_owned())).map(String::as_str),
        Some("cc")
    );
}

#[test]
fn an_uploaded_portrait_is_kept_in_the_database_until_nobody_uses_it() {
    let (_dir, db) = library();
    let other = Person { id: "8", ..HER };
    for person in [HER, other] {
        choose_portrait(&db, person, &picture("aa"), 1).unwrap();
    }
    keep_library_portrait(&db, HER, Some(&picture("bb")), 1).unwrap();
    assert_eq!(portrait_files(&db).unwrap(), ["bb"]);
    assert_eq!(uploaded(&db, "aa", Size::Small).unwrap().unwrap(), b"small aa");
    choose_portrait(&db, HER, &picture("dd"), 2).unwrap();
    assert_eq!(uploaded(&db, "aa", Size::Large).unwrap().unwrap(), b"large aa");
    show_found(&db, other, Field::Portrait).unwrap();
    assert_eq!(uploaded(&db, "aa", Size::Large).unwrap(), None);
    assert_eq!(uploaded(&db, "dd", Size::Large).unwrap().unwrap(), b"large dd");
}

#[test]
fn portrait_files_are_written_whole_and_the_unused_ones_go() {
    let dir = tempfile::tempdir().unwrap();
    let files = Portraits::new(dir.path());
    files.keep_only(&[]).unwrap();
    assert!(!files.has("aa"));
    files.keep(&picture("aa")).unwrap();
    files.keep(&picture("bb")).unwrap();
    assert!(files.has("aa"));
    assert_eq!(files.read("aa", Size::Small).unwrap().unwrap(), b"small aa");
    files.keep_only(&["bb".to_owned()]).unwrap();
    assert_eq!(files.read("aa", Size::Large).unwrap(), None);
    assert!(files.has("bb"));
    for bad in ["", "../aa", "a/b", "zz"] {
        assert!(!files.has(bad), "{bad:?}");
        assert_eq!(files.read(bad, Size::Large).unwrap(), None);
    }
}

const SHELF: &str = "
    INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','kavita',1,'Ann',x'00',1);
    INSERT INTO library_series(id) VALUES('w1'),('w2'),('w3'),('w4');
    INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at) VALUES
        ('c1','w1','member-a','1','1','origin',1),('c2','w2','member-a','1','2','origin',1),('c3','w3','member-a','1','3','origin',1),('c4','w4','member-a','1','4','origin',1);
    INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, seen)
        VALUES('member-a','1','1','Shelf','shelf','2026','2026',1);
    INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title, sort_title, isbn, added_at)
        VALUES('member-a','1','1','c1','w1',1,'Rivers','rivers',NULL,'2026'),
        ('member-a','1','2','c2','w2',2,'Roads','roads','0-306-40615-2','2026'),
        ('member-a','1','3','c3','w3',3,'Bridges','bridges',NULL,'2026'),
        ('member-a','1','4','c4','w4',4,'Secrets','secrets',NULL,'2026');
    INSERT INTO catalog_writer(connection_id, upstream_series, upstream_chapter, person_id, name, position) VALUES
        ('member-a','1','1','7','Much Written',0),('member-a','1','2','7','Much Written',0),
        ('member-a','1','3','8','Read Now',0),('member-a','1','4','9','Kept Private',0),('member-a','1','4','7','Much Written',1);
    INSERT INTO ai_book_policy(principal_id, book_id, private, revision) VALUES('ann','w4',1,1);";

fn names(db: &Connection) -> Vec<String> {
    writers(db, 1_000_000_000)
        .unwrap()
        .into_iter()
        .map(|one| one.name)
        .collect()
}

#[test]
fn the_writers_being_read_come_first_then_those_with_most_books_and_a_private_book_counts_for_nobody() {
    let (_dir, db) = library();
    db.execute_batch(SHELF).unwrap();
    assert_eq!(names(&db), ["Much Written", "Read Now"]);
    let books = writer_books(&db, HER).unwrap();
    let books: Vec<(&str, Option<&str>)> = books.iter().map(|b| (b.title.as_str(), b.isbn.as_deref())).collect();
    assert_eq!(books, [("Roads", Some("9780306406157")), ("Rivers", None)]);
    db.execute_batch(
        "INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e','w3','s','t');
         INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at)
            VALUES('ann','e','a.xhtml',0,1,999999999);",
    )
    .unwrap();
    assert_eq!(names(&db), ["Read Now", "Much Written"]);
    db.execute("UPDATE library_member SET enabled=0", []).unwrap();
    assert_eq!(names(&db).len(), 0);
}

#[test]
fn a_writer_with_a_portrait_of_the_librarys_own_is_marked() {
    let (_dir, db) = library();
    db.execute_batch(SHELF).unwrap();
    let pictured = |db: &Connection| writers(db, 0).unwrap().iter().find(|w| w.id == "7").unwrap().pictured;
    from_a_source(&db, "source:a", "portrait", None, Some("cc"));
    keep_library_portrait(&db, HER, None, 1).unwrap();
    assert!(!pictured(&db));
    show_nothing(&db, HER, Field::Portrait, 1).unwrap();
    assert!(pictured(&db));
}

fn says(source: &str) -> SourceSaid {
    let credit = SourceCredit {
        name: format!("The {source}"),
        licence: Some("CC0".to_owned()),
        ..SourceCredit::default()
    };
    SourceSaid {
        source: source.to_owned(),
        biographies: vec![SourceText {
            text: format!("From {source}"),
            language: Some("en".to_owned()),
            credit: credit.clone(),
        }],
        credit,
        born: Some(1775),
        died: None,
        sort_name: Some("Reed, Ann".to_owned()),
        pictured: true,
    }
}

#[test]
fn the_first_source_with_a_value_is_shown_and_the_next_takes_over_when_it_goes() {
    let (_dir, db) = library();
    for (source, version) in [("b", "bb"), ("a", "aa")] {
        keep_source_portrait(&db, HER, source, &says(source).credit, &picture(version), 1).unwrap();
    }
    sources_said(&db, HER, &[says("b"), says("a")], 1).unwrap();
    let shown = |db: &Connection| {
        let found = details(db, HER, "en").unwrap();
        (
            found.biography.unwrap().text,
            found.portrait.unwrap().version,
            found.years.unwrap().origin.name,
        )
    };
    assert_eq!(shown(&db), ("From b".to_owned(), "bb".to_owned(), "The b".to_owned()));
    sources_said(&db, HER, &[says("a"), says("b")], 2).unwrap();
    assert_eq!(shown(&db), ("From a".to_owned(), "aa".to_owned(), "The a".to_owned()));
    sources_said(&db, HER, &[says("b")], 3).unwrap();
    assert_eq!(shown(&db), ("From b".to_owned(), "bb".to_owned(), "The b".to_owned()));
    let kept = source_portraits(&db).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!((kept[0].source.as_str(), kept[0].version.as_str()), ("b", "bb"));
    forget_source_portrait(&db, HER, "b").unwrap();
    assert_eq!(source_portraits(&db).unwrap().len(), 0);
}

#[test]
fn sources_never_touch_what_the_library_or_an_admin_said() {
    let (_dir, db) = library();
    library_said(&db, "member-a", &[said("7", Some("From the library"), false)], 1).unwrap();
    show_nothing(&db, HER, Field::Portrait, 1).unwrap();
    sources_said(&db, HER, &[says("a")], 2).unwrap();
    keep_source_portrait(&db, HER, "a", &says("a").credit, &picture("aa"), 2).unwrap();
    let found = details(&db, HER, "en").unwrap();
    assert_eq!(
        (found.biography.unwrap().text.as_str(), found.portrait),
        ("From the library", None)
    );
    assert_eq!(found.years.unwrap().born, Some(1775));
    sources_said(&db, HER, &[], 3).unwrap();
    assert_eq!(shown_text(&db).as_deref(), Some("From the library"));
    assert_eq!(choice(&db, HER, Field::Portrait).unwrap(), Choice::Nothing);
    assert_eq!(details(&db, HER, "en").unwrap().years, None);
}

fn says_in(source: &str, languages: &[&str]) -> SourceSaid {
    let mut said = says(source);
    said.biographies = languages
        .iter()
        .map(|language| SourceText {
            text: format!("From {source} in {language}"),
            language: Some((*language).to_owned()),
            credit: SourceCredit {
                link: Some(format!("https://{language}.{source}.test")),
                ..said.credit.clone()
            },
        })
        .collect();
    said
}

#[test]
fn a_biography_is_shown_in_the_readers_language_then_in_english() {
    let (_dir, db) = library();
    let shown = |language: &str| {
        let biography = details(&db, HER, language).unwrap().biography.unwrap();
        (biography.text, biography.origin.link.unwrap_or_default())
    };
    sources_said(&db, HER, &[says_in("a", &["es", "en"]), says_in("b", &["fr"])], 1).unwrap();
    assert_eq!(shown("es"), ("From a in es".to_owned(), "https://es.a.test".to_owned()));
    assert_eq!(shown("en"), ("From a in en".to_owned(), "https://en.a.test".to_owned()));
    assert_eq!(shown("fr").0, "From b in fr");
    assert_eq!(shown("de").0, "From a in en");
    sources_said(&db, HER, &[says_in("a", &["es"]), says_in("b", &["en-GB"])], 2).unwrap();
    assert_eq!(
        (shown("en").0, shown("es").0),
        ("From b in en-GB".to_owned(), "From a in es".to_owned())
    );
    sources_said(&db, HER, &[says_in("a", &["es"])], 3).unwrap();
    assert_eq!(shown("en").0, "From a in es");
}

#[test]
fn an_admins_words_and_the_librarys_come_first_whatever_their_language() {
    let (_dir, db) = library();
    let shown = |language: &str| details(&db, HER, language).unwrap().biography.map(|one| one.text);
    sources_said(&db, HER, &[says_in("a", &["es", "en"])], 1).unwrap();
    library_said(&db, "member-a", &[said("7", Some("From the library"), false)], 1).unwrap();
    assert_eq!(shown("es").as_deref(), Some("From the library"));
    choose_biography(&db, HER, "Mine", Some("en"), 1).unwrap();
    assert_eq!(shown("es").as_deref(), Some("Mine"));
    show_nothing(&db, HER, Field::Biography, 1).unwrap();
    assert_eq!(shown("es"), None);
}
