use serde_json::json;
use wordperch_accounts_api::keys::Keys as _;
use wordperch_testkit::music::QUIET;

use super::world::{ANN, BOOK, World};
use crate::{Services, Tested};

const CHAPTERS: [&str; 2] = ["zephyr-arrives.xhtml", "zephyr-leaves.xhtml"];
const MARKS: [&str; 6] = ["zephyr", BOOK, "Lantern", "edition-9", "chapter", ANN];

async fn heard_with(more: &str) -> Vec<String> {
    let world = World::with("hello-remote", &[ANN]).await;
    let [arrives, leaves] = CHAPTERS;
    let edition = format!(
        "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('edition-9','{BOOK}','s9','v');
         INSERT INTO reading_resource VALUES('edition-9','{arrives}','Zephyr.','x'),('edition-9','{leaves}','Lantern.','x');
         {more}"
    );
    let store = world.api.store().unwrap();
    let added = store.write(|tx| -> wordperch_store::Result<()> { Ok(tx.execute_batch(&edition)?) });
    added.unwrap();
    let path = format!("me/books/{BOOK}/music");
    let pick = |item: &str, chapters: &[&str]| {
        let mut change =
            json!({"set": "music", "source": "hello-remote", "item": item, "edition": "edition-9", "on": true});
        if !chapters.is_empty() {
            change["chapters"] = json!(chapters);
        }
        change
    };
    let source = "me/music/hello-remote";
    let player = format!("{source}/player");
    world.get(ANN, "me/music").await;
    world.get(ANN, &format!("{source}/items?view=playlists")).await;
    world.ok(ANN, "PUT", &path, &pick("evening", &[])).await;
    world.ok(ANN, "PUT", &path, &pick(QUIET, &[leaves])).await;
    let study = json!({"destination": "study"});
    world.ok(ANN, "PUT", &format!("{source}/destinations"), &study).await;
    let play = json!({"action": "play", "item": "evening"});
    world.ok(ANN, "POST", &player, &play).await;
    let step = json!({"edition": "edition-9", "from": arrives, "to": leaves});
    let moved = world.ok(ANN, "POST", &format!("{path}/chapter"), &step).await;
    assert_eq!(moved["started"], json!(true));
    world.get(ANN, &format!("{path}?edition=edition-9")).await;
    world.get(ANN, &player).await;

    let address = world.service.address().trim_start_matches("http://");
    let heard = world.service.heard().into_iter();
    heard.map(|request| request.replace(address, "service")).collect()
}

fn tells_nothing(heard: &[String]) {
    assert!(heard.iter().any(|one| one.contains(QUIET)), "{heard:?}");
    for request in heard {
        let lower = request.to_lowercase();
        let found: Vec<&str> = MARKS
            .into_iter()
            .filter(|mark| lower.contains(&mark.to_lowercase()))
            .collect();
        assert!(found.is_empty(), "the plugin's service heard {found:?}: {request}");
    }
}

#[tokio::test]
async fn a_plugin_is_told_nothing_of_the_book_or_its_chapters() {
    tells_nothing(&Box::pin(heard_with("")).await);
}

#[tokio::test]
async fn a_plugin_cant_tell_that_a_book_is_private_from_ai() {
    let hidden =
        format!("INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('{ANN}','{BOOK}',1,1);");
    let private = Box::pin(heard_with(&hidden)).await;
    tells_nothing(&private);
    assert_eq!(private, Box::pin(heard_with("")).await);
}

#[test]
fn a_script_key_reaches_no_music() {
    let mut music = 0;
    let items = wordperch_contract::operations::paths().into_iter();
    for item in items.filter(|item| item.path.contains("music")) {
        for operation in item.operations {
            let method = operation.method.key().to_ascii_uppercase();
            let scope = <Tested as Services>::AccountsKeys::scope_for(&method, item.path);
            assert_eq!(scope, None, "{method} {}", item.path);
            music += 1;
        }
    }
    assert!(music > 10, "{music}");
}
