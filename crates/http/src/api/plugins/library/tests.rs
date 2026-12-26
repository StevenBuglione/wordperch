use std::sync::Arc;

use wordperch_plugins_api::library::{Caller, Library as _};

use super::Books;
use crate::Tested;
use crate::api::catalog::tests::Shelves;

const NOBODYS: [Caller; 2] = [Caller::ServerCode, Caller::Plugin];

impl Shelves {
    fn for_plugins(&self) -> Books {
        Books::new::<Tested>(Arc::clone(&self.house.server.store().unwrap()))
    }

    async fn kept(&self, cookie: &str, title: &str) -> String {
        let books = self.books(cookie).await;
        books.into_iter().find(|(known, _)| known == title).unwrap().1
    }
}

fn title(books: &Books, caller: &Caller, book: &str) -> Option<String> {
    books.book(caller, book).map(|facts| facts.title)
}

#[tokio::test]
async fn a_plugin_is_told_the_book_a_reader_has_open_in_the_folders() {
    let home = Shelves::new();
    let attic = home.library("Attic", "The Lantern Road", None);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let lantern = home.kept(&ada, "The Lantern Road").await;
    let (books, caller) = (home.for_plugins(), Caller::person(home.id("ada")));
    assert_eq!(title(&books, &caller, &lantern), None, "it isn't open");
    books.saw(&home.id("ada"), &lantern);
    let told = books.book(&caller, &lantern).unwrap();
    assert_eq!(
        (told.title.as_str(), told.authors),
        ("The Lantern Road", vec!["Mara Ellison".to_owned()])
    );

    home.only_sees("ada", &[&cellar]);
    assert_eq!(title(&books, &caller, &lantern), None, "the owner hid it");
    home.only_sees("ada", &[&attic]);
    assert_eq!(title(&books, &caller, &lantern).as_deref(), Some("The Lantern Road"));
    home.turn_off("ada");
    assert_eq!(title(&books, &caller, &lantern), None, "the reader is gone");
}

#[tokio::test]
async fn a_plugin_on_its_own_is_told_of_shared_books_and_never_of_someones_own() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    home.library("Hers", "The Glass Orchard", Some(&home.id("bea")));
    let lantern = home.kept(&ada, "The Lantern Road").await;
    let glass = home.kept(&bea, "The Glass Orchard").await;
    let books = home.for_plugins();
    for caller in &NOBODYS {
        assert_eq!(
            title(&books, caller, &lantern).as_deref(),
            Some("The Lantern Road"),
            "{caller:?}"
        );
        assert_eq!(title(&books, caller, &glass), None, "{caller:?}: it is only hers");
    }
    let (hers, theirs) = (home.id("bea"), home.id("ada"));
    books.saw(&hers, &glass);
    books.saw(&theirs, &glass);
    let told = |id: String| title(&books, &Caller::person(id), &glass);
    assert_eq!(told(hers).as_deref(), Some("The Glass Orchard"));
    assert_eq!(told(theirs), None);
}
