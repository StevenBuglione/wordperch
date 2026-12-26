use super::super::{Named, named, printed};
use super::kept::numbered;
use super::{Prepared, of_edition};

#[tokio::test]
async fn a_place_says_the_printed_chapter_as_soon_as_the_book_is_read() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    let (first, second) = numbered(&book);
    let places = || {
        let places = [
            (first.as_str(), 9),
            (&first, 20),
            (&first, 41),
            (&second, 4),
            (&second, 5),
            ("", 0),
        ];
        places.map(|(href, offset)| Some(book.place(href, offset))).to_vec()
    };
    let early = named(&book.server, places()).await;
    assert!(
        early.iter().all(|one| !one.printed()),
        "files are counted until it is known"
    );

    of_edition(&book.server, &book.edition).await.unwrap();
    let told = named(&book.server, places()).await;
    assert_eq!(told, named(&book.server, places()).await);
    let title = |number: i32| Some(format!("Chapter {number}"));
    let shown = told.iter().map(|one| (one.number, one.title.clone()));
    assert_eq!(
        shown.collect::<Vec<_>>(),
        [
            (None, None),
            (Some(7), title(7)),
            (Some(8), title(8)),
            (Some(8), title(8)),
            (Some(9), title(9)),
            (None, None)
        ]
    );
    assert!(told.iter().all(|one| one.chapters == Some(3)));
    let left: Vec<_> = told.iter().map(|one| one.words_left).collect();
    assert!(left[2] > left[3], "chapter 8 goes on in the next file: {left:?}");
    assert_eq!(left[5], None);

    let rows = printed(&book.server, &book.edition).await;
    assert_eq!(Named::of(rows, &book.place(&first, 20)).as_ref(), told.get(1));
}

#[tokio::test]
async fn a_book_of_files_keeps_its_own_names() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    of_edition(&book.server, &book.edition).await.unwrap();
    let told = named(&book.server, vec![Some(book.place("text/ch-1.xhtml", 40)), None]).await;
    assert_eq!(told[0].title.as_deref(), Some("Salt & Rope"));
    assert!(!told[0].printed());
    assert_eq!(told[1], Named::default());
}
