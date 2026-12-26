use std::fs;

use wordperch_folders_api::Folders as _;
use wordperch_library_api::members::Members as _;
use wordperch_store::now;
use wordperch_testkit::library::FakeKavita;

use super::details::names;
use super::*;
use crate::{Services, Tested};

const KNOWN: &str = "Jory Fenn";
const LOUD: &str = "JORY  Fénn";

impl Home {
    async fn with_a_folder(author: &str) -> (Self, FakeKavita, String) {
        let (home, kavita) = Self::of_two_readers().await;
        home.permit("carl", false, false, Some("[]"));
        let folder = home.folder("Attic");
        home.puts("Attic", &folder, "Marsh Notes", author);
        (home, kavita, folder)
    }

    fn folder(&self, name: &str) -> String {
        let files = self.house.server.library_files();
        fs::create_dir_all(files.root.join(name)).unwrap();
        let store = self.house.server.store().unwrap();
        store
            .write(|tx| {
                let id = <Tested as Services>::LibraryMembers::register(tx, name, name, "folder", now())?;
                <Tested as Services>::Folders::connect(tx, files.job(&id), name, false)?;
                Ok::<_, wordperch_store::Error>(id)
            })
            .unwrap()
    }

    fn puts(&self, name: &str, folder: &str, title: &str, author: &str) {
        let files = self.house.server.library_files();
        let path = files.root.join(name).join(format!("{title}.epub"));
        fs::write(path, volume(title, author, None, "")).unwrap();
        let store = self.house.server.store().unwrap();
        <Tested as Services>::Folders::scan(&store, files.job(folder), 64, now()).unwrap();
        self.house.server.folders.clear();
        self.house.server.home.libraries_changed();
    }

    async fn fenns(&self, who: &str) -> Vec<String> {
        self.starting(who, "jory").await
    }

    async fn starting(&self, who: &str, start: &str) -> Vec<String> {
        self.get(who, "books").await;
        let writers = self.writers(who).await;
        let written = |name: &&str| name.to_lowercase().starts_with(start);
        names(&writers).into_iter().filter(written).map(str::to_owned).collect()
    }
}

#[tokio::test]
async fn an_author_a_folder_also_has_is_one_author_by_itself() {
    let (home, _kavita, folder) = Home::with_a_folder(LOUD).await;
    assert_eq!(home.fenns(&home.ada).await, [KNOWN]);
    assert_eq!(home.fenns(&home.bea).await, [KNOWN]);
    let step = home.get(&home.house.owner, "admin/tidy").await["done"][0].clone();
    assert_eq!((&step["outcome"], &step["name"]), (&json!("joined"), &json!(KNOWN)));

    let path = format!("admin/tidy/steps/{}", text(&step, "id"));
    let undone = home.ask(&home.house.owner, "DELETE", &path, Value::Null).await;
    assert_eq!(undone.status, 200, "{}", undone.body);
    assert_eq!(home.fenns(&home.ada).await.len(), 2);
    home.puts("Attic", &folder, "Reed Songs", LOUD);
    assert_eq!(home.fenns(&home.ada).await.len(), 2, "taken back stays taken back");
    home.syncs().await;
    assert_eq!(home.fenns(&home.ada).await.len(), 2, "after the library's sync too");
}

#[tokio::test]
async fn the_next_sync_joins_an_author_the_folder_had_first() {
    let (home, _kavita, _) = Home::with_a_folder(KNOWN).await;
    home.house
        .db
        .execute("UPDATE catalog_sync SET libraries=NULL", [])
        .unwrap();
    assert_eq!(home.fenns(&home.ada).await.len(), 2, "nobody knows yet who sees what");
    home.syncs().await;
    assert_eq!(home.fenns(&home.ada).await, [KNOWN]);
}

#[tokio::test]
async fn two_authors_that_would_fit_stay_a_question() {
    let (home, _kavita, folder) = Home::with_a_folder(LOUD).await;
    home.puts("Attic", &folder, "Reed Songs", "Jory FENN");
    assert_eq!(home.fenns(&home.ada).await.len(), 3);
    let tidy = home.get(&home.house.owner, "admin/tidy").await;
    assert_eq!(tidy["done"], json!([]));
    assert_eq!(tidy["suggestions"][0]["sides"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn a_name_that_is_turned_around_or_shortened_stays_a_question() {
    for name in ["Fenn, Jory", "J. Fenn"] {
        let (home, _kavita, _) = Home::with_a_folder(name).await;
        home.get(&home.ada, "books").await;
        let tidy = home.get(&home.house.owner, "admin/tidy").await;
        assert_eq!(tidy["done"], json!([]), "{name}");
        assert_eq!(tidy["suggestions"][0]["about"], "author", "{name}");
    }
}

#[tokio::test]
async fn authors_stay_apart_when_someone_sees_only_one_of_the_libraries() {
    let (home, _kavita, _) = Home::with_a_folder(KNOWN).await;
    home.permit("carl", false, false, None);
    assert_eq!(home.fenns(&home.ada).await.len(), 2);
    assert_eq!(home.fenns(&home.carl).await, [KNOWN]);
}

#[tokio::test]
async fn authors_stay_apart_when_the_library_hides_something_from_a_reader() {
    let (home, _kavita, folder) = Home::with_a_folder(KNOWN).await;
    for hidden in ["age_rating=12", "libraries='[]'"] {
        let bea = home.id("bea");
        home.house
            .db
            .execute(
                &format!("UPDATE catalog_sync SET {hidden} WHERE principal_id=?"),
                [&bea],
            )
            .unwrap();
        home.puts("Attic", &folder, hidden, KNOWN);
        assert_eq!(home.fenns(&home.ada).await.len(), 2, "{hidden}");
    }
}

#[tokio::test]
async fn an_author_with_a_book_someone_may_not_see_stays_apart() {
    let (home, _kavita, _) = Home::with_a_folder("MARA QUILL").await;
    assert_eq!(home.starting(&home.ada, "mara").await.len(), 2);
    assert_eq!(home.starting(&home.bea, "mara").await.len(), 2);
}

#[tokio::test]
async fn a_private_book_joins_nothing() {
    let (home, _kavita) = Home::of_two_readers().await;
    home.permit("bea", true, true, None);
    home.permit("carl", false, false, Some("[]"));
    let own = home
        .alone(&home.bea, &volume("The Salt Road", "Nell Reed", None, ""))
        .await;
    assert_eq!(own["audience"], "private");
    let folder = home.folder("Attic");
    home.puts("Attic", &folder, "Marsh Notes", "NELL REED");
    home.get(&home.bea, "books").await;
    let tidy = home.get(&home.house.owner, "admin/tidy").await;
    assert_eq!((&tidy["done"], &tidy["suggestions"]), (&json!([]), &json!([])));
}
