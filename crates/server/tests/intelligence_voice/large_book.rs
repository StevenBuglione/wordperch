use std::fmt::Write as _;
use std::time::{Duration, Instant};

use wordperch_intelligence::Intelligence;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::rules::book_tools;
use wordperch_intelligence_api::rules::brief::{Near, brief};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_server::Domains;

use crate::world::{World, world};

const CHAPTERS: usize = 80;
const PARAGRAPHS: usize = 20;
const READ: usize = 72;
const ROOM: i32 = 60_000;
const TIMES: usize = 9;
const FIRST: [&str; 12] = [
    "Wren", "Tobias", "Mara", "Jory", "Ansel", "Brida", "Corin", "Delphine", "Edric", "Fenna", "Gareth", "Hollis",
];
const LAST: [&str; 10] = [
    "Hale", "Finch", "Marrow", "Quill", "Rook", "Sedge", "Thorne", "Vane", "Wick", "Yarrow",
];

fn person(which: usize) -> String {
    format!(
        "{} {}",
        FIRST[which % FIRST.len()],
        LAST[(which / FIRST.len()) % LAST.len()]
    )
}

fn paragraph(chapter: usize, at: usize) -> String {
    let seed = chapter * 31 + at * 7;
    let (one, two) = (person(seed % 97), person((seed * 5 + 3) % 113));
    let near = FIRST[(seed * 3) % FIRST.len()];
    let mut text = format!("In the morning {one} came down to the harbour, and {two} was waiting beside the boats.");
    for step in 0..6 {
        let _ = write!(
            text,
            " The water had risen past the {step} step of the old stair, and {near} said nothing about the lantern \
             that burned in the window of the keeper's house while the others carried the oil inside."
        );
    }
    text
}

fn whole(count: usize) -> i64 {
    i64::try_from(count).unwrap()
}

fn shelve(world: &World) {
    world
        .store
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO reading_edition(id, series_id, source_sha256, text_version)
                 VALUES('e1', 'b1', 'x', 'wp-epub-text-1');",
            )?;
            for chapter in 0..CHAPTERS {
                let href = format!("c{chapter}.xhtml");
                let mut text = format!("Chapter {}", chapter + 1);
                let mut spans = vec![(0, text.len())];
                for at in 0..PARAGRAPHS {
                    text.push('\n');
                    let start = text.len();
                    text.push_str(&paragraph(chapter, at));
                    spans.push((start, text.len()));
                }
                tx.execute(
                    "INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('e1', ?, ?, 'h')",
                    (&href, &text),
                )?;
                for (at, (start, end)) in spans.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO reading_block(edition_id, id, href, spine_index, start_utf16, end_utf16, sha256)
                         VALUES('e1', ?, ?, ?, ?, ?, 'h')",
                        (
                            format!("p{chapter}-{at}"),
                            &href,
                            whole(chapter),
                            whole(*start),
                            whole(*end),
                        ),
                    )?;
                }
                if chapter < READ {
                    tx.execute(
                        "INSERT INTO confirmed_reading_range VALUES('ann', 'e1', ?, 0, ?)",
                        (&href, whole(text.len())),
                    )?;
                }
            }
            Ok::<_, wordperch_store::Error>(())
        })
        .unwrap();
}

fn timed<T>(what: &str, mut work: impl FnMut() -> T) -> T {
    let mut took: Vec<Duration> = Vec::new();
    let mut last = None;
    for _ in 0..TIMES {
        let at = Instant::now();
        last = Some(work());
        took.push(at.elapsed());
    }
    took.sort();
    eprintln!(
        "TIMED {what}: median {:?}, slowest {:?}",
        took[TIMES / 2],
        took[TIMES - 1]
    );
    last.unwrap()
}

#[tokio::test]
#[ignore = "a timing measurement, not a check"]
async fn how_long_the_books_tools_take_on_a_large_book() {
    let world = world().await;
    shelve(&world);
    let read = || -> Scope {
        let read = |db: &rusqlite::Connection| Intelligence::read_scope::<Domains>(db, "ann", "e1", "b1");
        world.store.read(read).unwrap()
    };
    let scope = timed("loading what the reader has read", read);
    let units: usize = scope.passages.iter().map(|passage| passage.text.len()).sum();
    let place = scope.up_to.unwrap();
    eprintln!(
        "the read part holds {units} characters in {} passages, to chapter {place}",
        scope.passages.len()
    );
    let two = person(14);
    timed("search_book, one word", || {
        book_tools::search(&scope, "lantern", ROOM).unwrap()
    });
    timed("search_book, a phrase nobody wrote", || {
        book_tools::search(&scope, "keeper lighthouse", ROOM).unwrap()
    });
    timed("get_chapter", || {
        book_tools::chapter(
            &scope,
            place - 1,
            0,
            book_tools::Page {
                chars: 12_000,
                bytes: None,
            },
            ROOM,
        )
        .unwrap()
    });
    timed("xray, a first name", || book_tools::xray(&scope, "Wren").unwrap());
    timed("xray, a full name", || book_tools::xray(&scope, &two).unwrap());
    let near = Near {
        at: scope.passages.len() - 1,
        chapters: whole(CHAPTERS).try_into().unwrap(),
    };
    let told = timed("the brief a call opens with", || {
        brief(&scope, near, "The Lighthouse").unwrap()
    });
    eprintln!("the brief holds {} characters", told.chars().count());
}
