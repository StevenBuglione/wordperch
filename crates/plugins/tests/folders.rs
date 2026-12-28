#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;
#[path = "common/songs.rs"]
mod songs;

use std::fs;
use std::time::Duration;

use common::{ann, fixture, get};
use songs::{Home, home};
use wordperch_core::language::Language;
use wordperch_music_api::contract::{SONGS, wav};
use wordperch_plugins_api::folders::{MOST_FOLDERS, Overview};

const LAB: &str = "fixture.folders";

async fn lab() -> Home {
    let home = home();
    home.install(LAB, fixture("folder-lab").to_vec()).await;
    home
}

async fn asked(home: &Home, path: &str, query: &[(&str, &str)]) -> String {
    let running = home.lab.host.plugin(LAB).unwrap();
    let answer = get(&running, &ann(), path, &[], query).await.unwrap();
    answer.strip_prefix("200 ").unwrap().to_owned()
}

fn overview(home: &Home) -> Overview {
    home.lab.host.folders(LAB, Language::English).unwrap().unwrap()
}

fn choose(home: &Home, directory: &str) -> Result<String, String> {
    let chosen = home.lab.host.choose_folder(LAB, directory);
    chosen.map_err(|error| error.to_string())?;
    let mut folders = overview(home).folders.into_iter();
    Ok(folders.find(|folder| folder.directory == directory).unwrap().id)
}

#[tokio::test]
async fn a_folder_is_chosen_from_the_shared_folder_and_nowhere_else() {
    let home = lab().await;
    fs::create_dir_all(home.root().join("Quiet/inner")).unwrap();
    fs::create_dir(home.root().join("Loud")).unwrap();
    std::os::unix::fs::symlink("/etc", home.root().join("etc")).unwrap();
    for directory in [
        "..",
        "/etc",
        "etc",
        "Quiet/..",
        "Quiet/inner",
        "missing",
        ".",
        ".hidden",
    ] {
        assert_eq!(
            choose(&home, directory).unwrap_err(),
            "plugin_folder_unavailable",
            "{directory}"
        );
    }
    assert_eq!(overview(&home).available, ["Loud", "Quiet"]);
    assert_eq!(overview(&home).label, "Lab folders");
    let quiet = choose(&home, "Quiet").unwrap();
    assert_eq!(choose(&home, "Quiet").unwrap(), quiet);
    assert_eq!(choose(&home, "").unwrap_err(), "plugin_folder_overlaps");
    assert_eq!(overview(&home).available, ["Loud"]);
    home.lab.host.remove_folder(LAB, &quiet).unwrap();
    let again = home.lab.host.remove_folder(LAB, &quiet).unwrap_err();
    assert_eq!(again.to_string(), "plugin_folder_not_found");
    choose(&home, "").unwrap();
    assert_eq!(choose(&home, "Loud").unwrap_err(), "plugin_folder_overlaps");
    assert_eq!(overview(&home).available, Vec::<String>::new());
}

#[tokio::test]
async fn a_plugin_has_a_limited_number_of_folders() {
    let home = lab().await;
    for number in 0..=MOST_FOLDERS {
        fs::create_dir(home.root().join(number.to_string())).unwrap();
    }
    for number in 0..MOST_FOLDERS {
        choose(&home, &number.to_string()).unwrap();
    }
    let last = choose(&home, &MOST_FOLDERS.to_string());
    assert_eq!(last.unwrap_err(), "too_many_plugin_folders");
}

#[tokio::test]
async fn a_plugin_reads_what_was_granted_and_nothing_else() {
    let home = lab().await;
    home.put("Quiet/a.txt", "words");
    home.put("Quiet/deep/b.txt", "more");
    home.put("Quiet/other.pdf", "not asked for");
    home.put("Loud/secret.txt", "private");
    std::os::unix::fs::symlink("../Loud/secret.txt", home.root().join("Quiet/link.txt")).unwrap();
    std::os::unix::fs::symlink("../Loud", home.root().join("Quiet/up")).unwrap();
    let quiet = choose(&home, "Quiet").unwrap();
    assert_eq!(
        asked(&home, "chosen", &[]).await,
        format!(r#"[["{quiet}","Quiet"]]"#),
        "a plugin learns a name, never where the folder is"
    );
    assert_eq!(
        asked(&home, "walk", &[("folder", &quiet)]).await,
        r#"{"Ok":[["a.txt","deep/b.txt"],2]}"#
    );
    let open = async |path: &str, more: &[(&str, &str)]| {
        let query = [&[("folder", quiet.as_str()), ("path", path)], more].concat();
        asked(&home, "open", &query).await
    };
    assert_eq!(open("deep/b.txt", &[]).await, r#""4 more""#);
    assert_eq!(open("a.txt", &[("offset", "3")]).await, r#""5 ds""#);
    assert_eq!(open("a.txt", &[("offset", "99")]).await, r#""5 ""#);
    assert_eq!(open("a.txt", &[("stamp", "an older one")]).await, r#""changed""#);
    for path in [
        "../Loud/secret.txt",
        "link.txt",
        "up/secret.txt",
        "/etc/passwd",
        "deep/../a.txt",
        "deep",
        "",
    ] {
        assert_eq!(open(path, &[]).await, r#""not found""#, "{path}");
        assert_eq!(open(path, &[("stamp", "x")]).await, r#""not found""#, "{path}");
    }
    for folder in ["Loud", "Quiet", "", "../music"] {
        let query = [("folder", folder), ("path", "secret.txt")];
        assert_eq!(asked(&home, "open", &query).await, r#""not found""#);
        assert_eq!(asked(&home, "walk", &query).await, r#"{"Err":"not found"}"#);
        assert_eq!(asked(&home, "describe", &query).await, r#"{"Err":"not found"}"#);
        assert_eq!(asked(&home, "cover", &query).await, r#"{"Err":"not found"}"#);
    }
    home.lab.host.remove_folder(LAB, &quiet).unwrap();
    assert_eq!(open("a.txt", &[]).await, r#""not found""#);
    assert_eq!(asked(&home, "chosen", &[]).await, "[]");
}

#[tokio::test]
async fn one_plugins_folder_is_not_anothers() {
    let home = lab().await.with_music_files().await;
    home.put("Quiet/a.txt", "words");
    home.choose("Quiet").unwrap();
    let theirs = home.folder().id;
    let query = [("folder", theirs.as_str()), ("path", "a.txt")];
    assert_eq!(asked(&home, "open", &query).await, r#""not found""#);
    assert_eq!(asked(&home, "chosen", &[]).await, "[]");
}

#[tokio::test]
async fn open_files_and_files_read_at_once_are_limited() {
    let home = lab().await;
    home.put("Quiet/a.wav", wav(&SONGS[0]));
    home.put("Quiet/b.txt", "not a song");
    let quiet = choose(&home, "Quiet").unwrap();
    let song = [("folder", quiet.as_str()), ("path", "a.wav")];
    assert_eq!(asked(&home, "crowd", &song).await, r#"{"Ok":8}"#);
    assert_eq!(
        asked(&home, "crowd", &song).await,
        r#"{"Ok":8}"#,
        "they close with the call"
    );
    assert_eq!(asked(&home, "describe", &song).await, r#"{"Ok":["Tide"]}"#);
    let words = [("folder", quiet.as_str()), ("path", "b.txt")];
    assert_eq!(asked(&home, "describe", &words).await, r#"{"Ok":[null]}"#);
    let missing = [("folder", quiet.as_str()), ("path", "../Quiet/a.wav")];
    assert_eq!(asked(&home, "describe", &missing).await, r#"{"Ok":[]}"#);
    let many = [&song[..], &[("count", "65")]].concat();
    assert_eq!(
        asked(&home, "describe", &many).await,
        r#"{"Err":"refused: At most 64 files are read at once."}"#
    );
}

#[tokio::test]
async fn records_are_kept_in_order_searched_and_limited() {
    let home = lab().await;
    assert_eq!(
        asked(&home, "kept", &[]).await,
        r#"[["1","2"],["3"],["2","4"],["1"],[],["4"],["4","1"],["Names and ids are 1 to 200 characters."],["4"],[]]"#
    );
    let refused = asked(&home, "refusals", &[]).await;
    let refused: Vec<String> = serde_json::from_str(&refused).unwrap();
    assert_eq!(
        refused,
        [
            "An entry's order is limited to 4000 characters.",
            "An entry's words is limited to 2000 characters.",
            "An entry's value is limited to 16000 characters.",
            "Names and ids are 1 to 200 characters.",
            "At most 5000 changes are made at once.",
            ""
        ]
    );
}

async fn looks(home: &Home, least: usize) {
    let enough = async {
        while asked(home, "looks", &[]).await.parse::<usize>().unwrap() < least {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), enough).await.unwrap();
}

async fn reported(home: &Home, expected: (u32, u32, Option<&str>)) {
    let told = async {
        loop {
            let folder = overview(home).folders.remove(0);
            if (folder.ready, folder.waiting, folder.problem.as_deref()) == expected {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let told = tokio::time::timeout(Duration::from_secs(10), told).await;
    assert!(told.is_ok(), "{:?} is not {expected:?}", overview(home).folders);
}

#[tokio::test]
async fn a_plugin_with_folders_looks_at_once_and_again_while_files_wait() {
    let home = home();
    home.put("Quiet/a.txt", "words");
    home.install(LAB, fixture("folder-lab").to_vec()).await;
    looks(&home, 1).await;
    choose(&home, "Quiet").unwrap();
    looks(&home, 3).await;
    tokio::time::sleep(Duration::from_millis(1_200)).await;
    assert_eq!(asked(&home, "looks", &[]).await, "3", "nothing waits any more");
    reported(&home, (2, 0, None)).await;
    home.lab.host.look_again(LAB).unwrap();
    looks(&home, 4).await;
    reported(&home, (3, 0, Some("folder_empty"))).await;
}

#[tokio::test]
async fn a_plugin_that_never_asked_for_folders_has_none() {
    let home = home();
    home.put("Quiet/a.txt", "words");
    home.lab.running_lab().await;
    assert!(home.lab.host.folders(common::LAB, Language::English).unwrap().is_none());
    let refused = home.lab.host.choose_folder(common::LAB, "Quiet").unwrap_err();
    assert_eq!(refused.to_string(), "plugin_folder_not_found");
}
