use super::super::*;
use super::added::{PATH, text, volume};
use super::covers::photo;
use super::joined;

impl Server {
    fn shows(&self, reader: &str, item: &Value, audience: &str) {
        let path = format!("{PATH}/{}/audience", text(item, "id"));
        let shown = self.ask("PUT", &path, Some(reader), Some(&json!({"audience": audience})));
        assert_eq!(shown.status, 200, "{}", shown.body);
    }

    fn finds(&self, reader: &str, word: &str, book: &str) -> bool {
        let found = self.ask("GET", &format!("search?query={word}"), Some(reader), None);
        assert_eq!(found.status, 200, "{}", found.body);
        found.body.to_string().contains(book)
    }

    fn sees(&self, reader: &str, book: &str) -> [bool; 4] {
        let there = |path: &str| self.ask("GET", path, Some(reader), None).status != 404;
        [
            self.ask("GET", "books", Some(reader), None)
                .body
                .to_string()
                .contains(book),
            self.finds(reader, "Diary", book),
            there(&format!("books/{book}")),
            there(&format!("books/{book}/detail")),
        ]
    }
}

#[test]
fn a_book_made_private_since_the_backup_stays_private_after_a_restore() {
    let server = Server::begun(plugin::BUILT.into(), |_| {});
    let (bea, carl) = (joined(&server, "bea"), joined(&server, "carl"));
    let diary = server.adds_a_book(&bea, "the-diary", &volume("A Diary", 400));
    server.shows(&bea, &diary, "everyone");
    let book = text(&diary["book"], "id").to_owned();
    server.until("everyone sees it", || server.sees(&carl, &book) == [true; 4]);
    server.chooses(&bea, &book, &photo(300, 450));
    let picture = server.cover(&bea, &book).body;
    assert!(server.cover(&carl, &book).body == picture, "everyone sees its cover");
    let shared = server.back_up();

    server.shows(&bea, &diary, "private");
    server.until("only its reader sees it", || server.sees(&carl, &book) == [false; 4]);
    assert_eq!(server.cover(&carl, &book).status, 404);
    assert_eq!(server.restore(&shared)["state"], "done");
    assert_eq!(server.sees(&carl, &book), [false; 4], "right after the restore");
    assert_eq!(server.cover(&carl, &book).status, 404);
    server.until("its reader still has it", || server.sees(&bea, &book) == [true; 4]);
    assert_eq!(
        server.sees(&carl, &book),
        [false; 4],
        "and once the library was read again"
    );
    assert_eq!(server.cover(&carl, &book).status, 404);
    assert!(
        server.cover(&bea, &book).body == picture,
        "its reader has the same cover"
    );
    let item = server.ask("GET", &format!("{PATH}/{}", text(&diary, "id")), Some(&bea), None);
    assert_eq!(item.body["audience"], "private");
}
