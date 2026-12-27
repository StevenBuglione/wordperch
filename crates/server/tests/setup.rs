#![cfg(test)]

use workspace_hack as _;

mod desk;

use std::cell::RefCell;
use std::fs;

use desk::Desk;
use wordperch_accounts::owner::{self, Claim, Stay};
use wordperch_folders::Folders;
use wordperch_folders_api::{Files, Folders as _};
use wordperch_manager_api::{
    Books, Code, Guide, Need, Part, PartState, Progress, Setup, SetupState, Shelves, Tailscale, Watch,
};
use wordperch_store::{DATABASE_FILE, Store};

const BOOK: &[u8] = include_bytes!("../../../tests/fixtures/ebooks/orchard.epub");

struct Person<'a> {
    desk: &'a Desk,
    links: RefCell<Vec<String>>,
}

impl Watch for Person<'_> {
    fn told(&self, _: &Progress) {}
}

impl Guide for Person<'_> {
    fn needs(&self, need: &Need) {
        self.links.borrow_mut().push(need.link.clone());
        let (_, code) = need.link.split_once("#/setup?code=").unwrap();
        self.claims(code);
        self.desk.sql(
            "INSERT OR IGNORE INTO library_connection(id,base_url) VALUES('native-folders','folder:');
             INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
               VALUES('ada-id','native-folders','1','Ada',x'01',1);",
        );
    }

    fn tailscale(&self) -> Option<Tailscale> {
        None
    }

    fn books(&self, _: &Shelves) -> Option<Books> {
        None
    }
}

impl Person<'_> {
    fn claims(&self, code: &str) {
        let store = store(self.desk);
        let claimed = store
            .write(|tx| owner::claim(tx, code, "Ada", Stay::Brief, wordperch_store::now()))
            .unwrap();
        assert!(matches!(claimed, Claim::Success(_)), "the link's code doesn't work");
    }
}

fn store(desk: &Desk) -> Store {
    Store::open(desk.state().join(DATABASE_FILE)).unwrap()
}

fn novels(desk: &Desk) -> std::path::PathBuf {
    let folder = desk.path("ada/Novels");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("orchard.epub"), BOOK).unwrap();
    folder
}

fn begin(desk: &Desk) -> Setup {
    Setup {
        bundle: Some(desk.bundle(1)),
        look_in: Some(desk.path("ada")),
        waits: true,
        watched: true,
        ..Setup::default()
    }
}

fn state_of(state: &SetupState, part: Part) -> PartState {
    state.parts.iter().find(|found| found.part == part).unwrap().state
}

#[test]
fn a_clean_computer_ends_with_an_owner_and_their_own_books() {
    let desk = Desk::clean();
    let folder = novels(&desk);
    let person = Person {
        desk: &desk,
        links: RefCell::default(),
    };
    let request = Setup {
        books: Some(Books::Folder(folder.clone())),
        ..begin(&desk)
    };
    let state = desk.sets_up(&request, &person).unwrap();
    assert!(state.finished, "{state:?}");
    assert!(
        state.parts.iter().any(|part| part.message.contains("with 1 book")),
        "{state:?}"
    );
    assert_eq!(person.links.borrow().len(), 1);

    let store = store(&desk);
    let id: String = store
        .read(|db| {
            Ok::<_, wordperch_store::Error>(
                db.query_row("SELECT connection_id FROM folder_source", [], |row| row.get(0))?,
            )
        })
        .unwrap();
    let root = desk.state().join("library-files");
    let files = Files {
        originals: desk.state().join("originals"),
        root,
    };
    let job = files.job(&id);
    assert_eq!(Folders::scan(&store, job, 10, 5).unwrap().indexed, 1);
    let books = store.read(|db| Folders::list(db, &id)).unwrap();
    assert_eq!(books.first().unwrap().path, "orchard.epub");

    let again = desk.sets_up(&request, &person).unwrap();
    assert!(again.finished && again.person.is_none());
    let sources: i64 = desk
        .db()
        .query_row("SELECT count(*) FROM folder_source", [], |row| row.get(0))
        .unwrap();
    assert_eq!(sources, 1, "the same folder is added once");
}

#[test]
fn books_can_wait_and_come_later() {
    let desk = Desk::clean();
    let person = Person {
        desk: &desk,
        links: RefCell::default(),
    };
    let later = Setup {
        books: Some(Books::Later),
        ..begin(&desk)
    };
    let state = desk.sets_up(&later, &person).unwrap();
    assert!(state.finished);
    assert_eq!(state_of(&state, Part::Books), PartState::Later);
    let now = Setup {
        books: Some(Books::Folder(novels(&desk))),
        ..begin(&desk)
    };
    let state = desk.sets_up(&now, &person).unwrap();
    assert_eq!(state_of(&state, Part::Books), PartState::Done);
}

#[test]
fn the_servers_own_folder_is_refused_and_nothing_is_added() {
    let desk = Desk::clean();
    let first = Setup {
        waits: false,
        ..begin(&desk)
    };
    let begun = desk.sets_up(&first, &()).unwrap();
    let shown = begun.person.unwrap();
    assert!(shown.holds_code && shown.link.contains("#/setup?code="));
    for folder in [desk.state(), desk.path("nowhere"), desk.path("bundle-1.tar")] {
        let wrong = Setup {
            books: Some(Books::Folder(folder)),
            ..first.clone()
        };
        let problem = desk.sets_up(&wrong, &()).unwrap_err();
        assert_eq!(problem.code, Code::BooksRefused, "{problem:?}");
    }
    let kept: i64 = desk
        .db()
        .query_row("SELECT count(*) FROM library_member", [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, 0, "a refused folder leaves no library behind");
}

#[test]
fn a_folder_with_only_audiobooks_is_not_called_empty() {
    let desk = Desk::clean();
    let folder = desk.path("ada/Listening");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("The Tide.m4b"), b"sound").unwrap();
    let request = Setup {
        books: Some(Books::Folder(folder)),
        waits: false,
        ..begin(&desk)
    };
    let state = desk.sets_up(&request, &()).unwrap();
    let said: Vec<&str> = state.parts.iter().map(|part| part.message.as_str()).collect();
    assert!(said.iter().any(|said| said.contains("with audiobooks.")), "{said:?}");
}
