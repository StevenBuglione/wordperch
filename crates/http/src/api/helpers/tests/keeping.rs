use serde_json::{Value, json};

use super::{OPERATION, PATH, Shelves, ZONE, ids, turned, words};
use crate::Tested;
use crate::api::export;
use crate::api::signed_in::tests::From;

#[tokio::test]
async fn a_preview_is_made_of_the_readers_own_books_and_writes_nothing() {
    let shelves = Shelves::new().await;
    shelves.stocked.finish(&shelves.stocked.ada, "carmilla", 5);
    let seen = shelves.preview("sunday-pick", json!([])).await;
    assert_eq!(seen["name"], "Sunday pick");
    assert_eq!(seen["title"], "Your first Sunday");
    assert_eq!(
        (&seen["fits"], &seen["fitsWords"]),
        (&json!(2), &json!("one of 2 that fit"))
    );
    let mut books = ids(&seen["card"]);
    books.sort_unstable();
    assert_eq!(books, ["the-lifted-veil", "the-time-machine"]);
    assert!(
        seen["card"]["books"][0]["length"]
            .as_str()
            .unwrap()
            .starts_with("About")
    );
    assert_eq!(
        shelves.count("helper") + shelves.count("helper_row") + shelves.count("helper_reader"),
        0
    );

    let shorter = shelves
        .preview("sunday-pick", json!([{ "place": "choices.evening", "value": "90" }]))
        .await;
    assert_eq!(ids(&shorter["card"]), ["the-lifted-veil"]);
    assert_ne!(shorter["fingerprint"], seen["fingerprint"]);
    assert_eq!(shorter["card"]["books"][0]["coverState"], Value::Null);
    shelves.stocked.run(
        "INSERT INTO cover_check(copy_id,verdict,digest,rules,library_changed_at,checked_at)
         SELECT copy_id,'printed_page',x'01',1,'',1 FROM catalog_book WHERE book_id='the-lifted-veil'",
        [],
    );
    let daily = [("rules.pick.when.0.time.day", "every-day"), ("choices.evening", "90")]
        .map(|(place, value)| json!({ "place": place, "value": value }));
    let drawn = shelves.preview("sunday-pick", json!(daily)).await;
    assert_eq!(drawn["card"]["books"][0]["coverState"], "replaced");
    assert_eq!(drawn["name"], "Daily pick");
    for bad in [
        json!([{ "place": "choices.evening", "value": "9000" }]),
        json!([{ "place": "nothing", "value": "1" }]),
    ] {
        let asked = json!({ "example": "sunday-pick", "changes": bad, "zone": ZONE });
        let (status, body) = shelves.ask("POST", "me/helpers/preview", asked).await;
        assert_eq!((status, &body["code"]), (422, &json!("invalid_helper")));
    }
}

#[tokio::test]
async fn a_kept_helper_has_a_page_a_history_and_a_way_back() {
    let shelves = Shelves::new().await;
    let seen = shelves.preview("sunday-pick", json!([])).await;
    let page = shelves.keep("sunday-pick", json!([]), 1).await;
    let id = page["id"].as_str().unwrap().to_owned();
    let own = format!("{PATH}/{id}");
    assert_eq!((&page["state"], &page["onTv"]), (&json!("on"), &json!(false)));
    assert_eq!(ids(&page["card"]), [ids(&seen["card"])[0]]);
    assert_eq!(page["card"]["books"][0]["day"], page["next"]);
    let listed = shelves.done("GET", PATH, Value::Null).await["helpers"][0].take();
    assert_eq!(listed["books"][0]["id"], page["card"]["books"][0]["id"]);
    assert_eq!(listed["line"], page["next"]);
    assert_eq!(shelves.count("helper_run"), 0);
    assert_eq!(page["card"]["press"]["words"], "Pick another");
    assert!(page["next"].as_str().unwrap().contains("4 pm"), "{page}");
    assert!(words(&page["sentences"][0]).contains("Sunday"), "{page}");
    assert_eq!(shelves.keep("sunday-pick", json!([]), 1).await["id"], page["id"]);
    assert_eq!(shelves.count("helper"), 1);

    let press = |nth: u8| json!({ "operationId": format!("{OPERATION}{nth}"), "rule": "pick" });
    let first = shelves.done("POST", &format!("{own}/press"), press(2)).await;
    assert_eq!(ids(&first["card"]).len(), 1);
    assert_ne!(ids(&first["card"]), [ids(&seen["card"])[0]]);
    let again = shelves.done("POST", &format!("{own}/press"), press(2)).await;
    assert_eq!(ids(&again["card"]), ids(&first["card"]));
    let second = shelves.done("POST", &format!("{own}/press"), press(3)).await;
    assert_eq!(ids(&second["card"]).len(), 2);
    assert_eq!(ids(&second["card"])[1], ids(&first["card"])[0]);
    assert_eq!(shelves.count("reader_inbox_item"), 0);

    let history = shelves.done("GET", &format!("{own}/history"), Value::Null).await;
    let runs = history["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(
        (&runs[0]["pressed"], &runs[0]["told"], &runs[0]["undo"]),
        (&json!(true), &json!(false), &json!("possible"))
    );
    let undo = format!("{own}/runs/{}/undo", runs[0]["id"].as_str().unwrap());
    let undone = shelves.done("POST", &undo, Value::Null).await;
    assert_eq!(ids(&undone["card"]), ids(&first["card"]));

    let edit = json!({ "changes": [{ "place": "choices.evening", "value": "90" }] });
    shelves.done("PATCH", &own, edit).await;
    let history = shelves.done("GET", &format!("{own}/history"), Value::Null).await;
    let versions = history["versions"].as_array().unwrap();
    assert_eq!((versions.len(), &versions[0]["now"]), (2, &json!(true)));
    let earlier = versions.iter().find(|one| one["now"] == false).unwrap();
    let back = shelves
        .done("PATCH", &own, json!({ "backTo": earlier["version"] }))
        .await;
    assert_eq!(back["sentences"], page["sentences"]);

    let paused = shelves.done("PATCH", &own, json!({ "on": false })).await;
    assert_eq!((&paused["state"], paused.get("next")), (&json!("paused"), None));
    let (status, _) = shelves.ask("PATCH", &own, json!({ "on": true, "onTv": true })).await;
    assert_eq!(status, 422);
    shelves.done("DELETE", &own, Value::Null).await;
    assert_eq!(shelves.ask("GET", &own, Value::Null).await.0, 404);
    assert_eq!(shelves.count("helper_row") + shelves.count("helper_run"), 0);
}

#[tokio::test]
async fn a_collection_that_goes_away_makes_the_helper_wait_and_ask() {
    let shelves = Shelves::new().await;
    shelves.stocked.shelve("Short evenings", "manual", &["carmilla"]);
    shelves
        .stocked
        .shelve("Winter reading", "manual", &["persuasion", "the-lifted-veil"]);
    let chosen = json!([{ "place": "choices.shelf", "value": "Short evenings" }]);
    let page = shelves.keep("sunday-pick", chosen, 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    let options = turned(&page, "choices.shelf")["options"].as_array().unwrap();
    assert_eq!(
        (&options[1]["words"], &options[1]["count"]),
        (&json!("Winter reading"), &json!(2))
    );
    let covers = [0, 1].map(|at| options[1]["books"][at]["id"].as_str().unwrap());
    assert_eq!(covers, ["persuasion", "the-lifted-veil"]);

    shelves
        .stocked
        .run("DELETE FROM reader_shelf WHERE id='Short evenings'", []);
    let page = shelves.done("GET", &own, Value::Null).await;
    assert_eq!(page["state"], "waiting");
    assert_eq!(turned(&page, "choices.shelf")["lost"], true);
    let list = shelves.done("GET", PATH, Value::Null).await;
    assert_eq!(list["helpers"][0]["line"], "Which collection now?");
    let now = json!({ "changes": [{ "place": "choices.shelf", "value": "Winter reading" }] });
    assert_eq!(shelves.done("PATCH", &own, now).await["state"], "on");
}

#[tokio::test]
async fn the_television_shows_only_what_the_reader_said_yes_to() {
    let shelves = Shelves::new().await;
    shelves.stocked.pair_a_tv();
    let page = shelves.keep("sunday-pick", json!([]), 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    let press = |nth: u8| json!({ "operationId": format!("{OPERATION}{nth}"), "rule": "pick" });
    shelves.done("POST", &format!("{own}/press"), press(2)).await;
    let mine = shelves.done("GET", "home", Value::Null).await;
    assert_eq!(mine["helpers"]["cards"][0]["name"], "Sunday pick");

    let (status, home) = shelves.on_the_tv("GET", "display/home", Value::Null).await;
    assert_eq!((status, home.get("helpers")), (200, None));
    let there = format!("display/{own}/press");
    let (status, body) = shelves.on_the_tv("POST", &there, press(3)).await;
    assert_eq!((status, &body["code"]), (404, &json!("helper_not_found")));

    shelves.done("PATCH", &own, json!({ "onTv": true })).await;
    let (_, home) = shelves.on_the_tv("GET", "display/home", Value::Null).await;
    assert_eq!(ids(&home["helpers"]["cards"][0]["card"]).len(), 1);
    let (status, page) = shelves.on_the_tv("POST", &there, press(3)).await;
    assert_eq!((status, ids(&page["card"]).len()), (200, 2));
}

#[tokio::test]
async fn home_offers_a_first_helper_once_after_the_third_book() {
    let shelves = Shelves::new().await;
    let ada = shelves.stocked.ada.clone();
    for (at, book) in (1..).zip(["carmilla", "persuasion"]) {
        shelves.stocked.finish(&ada, book, at);
    }
    let home = shelves.done("GET", "home", Value::Null).await;
    assert_eq!(home.get("helpers"), None);
    shelves.stocked.finish(&ada, "middlemarch", 9);
    let home = shelves.done("GET", "home", Value::Null).await;
    assert_eq!(home["helpers"], json!({ "offer": true, "cards": [] }));
    shelves.done("DELETE", "me/helpers/offer", Value::Null).await;
    let home = shelves.done("GET", "home", Value::Null).await;
    assert_eq!(home.get("helpers"), None);
}

#[tokio::test]
async fn an_admin_turns_helpers_off_and_sees_only_their_cost() {
    let shelves = Shelves::new().await;
    let owner = shelves.stocked.linked.house.owner.clone();
    let page = shelves.keep("nearly-done", json!([]), 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    assert_eq!(shelves.ask("GET", "admin/helpers", Value::Null).await.0, 403);
    let house = &shelves.stocked.linked.house;
    let cost = house.call("GET", "admin/helpers", &owner, Value::Null).await;
    assert_eq!(
        (cost.status, &cost.body["on"], &cost.body["helpers"]),
        (200, &json!(true), &json!(1))
    );
    assert!(!cost.body.to_string().contains("Nearly done"));

    let everybody = house.call("PUT", "admin/helpers", &owner, json!({ "on": false })).await;
    assert_eq!((everybody.status, &everybody.body["on"]), (200, &json!(false)));
    let (status, body) = shelves.ask("GET", &own, Value::Null).await;
    assert_eq!((status, &body["code"]), (403, &json!("helpers_off")));
    assert_eq!(shelves.done("GET", "me", Value::Null).await.get("helpers"), None);
    assert_eq!(shelves.ask("GET", PATH, Value::Null).await.0, 403);

    house.call("PUT", "admin/helpers", &owner, json!({ "on": true })).await;
    assert_eq!(shelves.done("GET", "me", Value::Null).await["helpers"], true);
    let ada = &shelves.stocked.ada;
    house
        .call("PUT", "admin/helpers", &owner, json!({ "reader": ada, "on": false }))
        .await;
    assert_eq!(shelves.ask("GET", PATH, Value::Null).await.0, 403);
    let unknown = house
        .call(
            "PUT",
            "admin/helpers",
            &owner,
            json!({ "reader": "nobody", "on": false }),
        )
        .await;
    assert_eq!(unknown.status, 404);
}

#[tokio::test]
async fn helpers_are_their_readers_alone_and_move_with_their_export() {
    let shelves = Shelves::new().await;
    let page = shelves.keep("sunday-pick", json!([]), 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    let press = json!({ "operationId": format!("{OPERATION}2"), "rule": "pick" });
    let pressed = shelves.done("POST", &format!("{own}/press"), press).await;
    let house = &shelves.stocked.linked.house;
    let ben = house.enroll("ben", From::App("phone", "Test phone")).await;
    for method in ["GET", "DELETE"] {
        let (status, _) = shelves.as_reader(&ben, method, &own).await;
        assert!((400..500).contains(&status), "{method}: {status}");
    }
    assert_eq!(shelves.count("helper"), 1);

    let options = serde_json::from_value(json!({ "format": "json" })).unwrap();
    let file = export::exported::<Tested>(&house.db, &shelves.stocked.ada, "Ada", 5, &options).unwrap();
    let export: Value = serde_json::from_slice(&file.bytes).unwrap();
    let kept = export.get("helpers").unwrap();
    assert_eq!(
        (&kept[0]["example"], &kept[0]["onTv"]),
        (&json!("sunday-pick"), &json!(false))
    );
    shelves.done("DELETE", &own, Value::Null).await;
    let report = shelves.done("POST", "me/import", export.clone()).await;
    assert_eq!(report["helpers"], 1);
    let report = shelves.done("POST", "me/import", export).await;
    assert_eq!(report["helpers"], 0);
    let list = shelves.done("GET", PATH, Value::Null).await;
    let back = format!("{PATH}/{}", list["helpers"][0]["id"].as_str().unwrap());
    let back = shelves.done("GET", &back, Value::Null).await;
    assert_eq!(ids(&back["card"]), ids(&pressed["card"]));
}

#[tokio::test]
async fn a_book_being_read_says_what_is_left_and_never_its_whole_length() {
    let shelves = Shelves::new().await;
    let stocked = &shelves.stocked;
    stocked.run(
        "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1','persuasion','sha','wp-text-1')",
        [],
    );
    stocked.run(
        "INSERT INTO reading_resource VALUES('e1','a',?,'sha')",
        [&"word ".repeat(1000)],
    );
    stocked.run(
        "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) VALUES(?,'e1','a',4500,1,5)",
        [&stocked.ada],
    );
    let page = shelves.keep("nearly-done", json!([]), 1).await;
    let shown = &page["card"]["books"][0];
    assert_eq!(
        (&shown["id"], &shown["progressPercent"]),
        (&json!("persuasion"), &json!(90))
    );
    assert_eq!(shown.get("length"), None);
    let home = shelves.done("GET", "home", Value::Null).await;
    let card = &home["helpers"]["cards"][0]["card"]["books"][0];
    let open = &home["featured"];
    assert_eq!(open["id"], "persuasion");
    assert_eq!(
        (&card["wordsLeft"], &card["minutesLeft"]),
        (&open["wordsLeft"], &open["minutesLeft"])
    );
}

#[tokio::test]
async fn before_it_is_kept_a_helper_says_when_it_runs_what_it_sees_and_that_it_asks_no_ai() {
    let shelves = Shelves::new().await;
    for (example, when, sees) in [
        (
            "sunday-pick",
            "Every Sunday at 4 pm",
            "your books and how far you are in them",
        ),
        ("morning-line", "Every day at 7:30 am", "your highlights and notes"),
        ("nearly-done", "On Home", "your books and how far you are in them"),
    ] {
        let seen = shelves.preview(example, json!([])).await;
        let said: String = seen["sentences"].as_array().unwrap().iter().map(words).collect();
        assert!(said.contains(when), "{example}: {said}");
        let may = format!("It can see {sees}. It can’t change anything, and it doesn’t ask an AI.");
        assert_eq!(seen["may"], may);
    }
    assert_eq!(shelves.count("helper"), 0);
}

#[tokio::test]
async fn one_helper_that_cannot_be_read_leaves_the_others_in_place() {
    let shelves = Shelves::new().await;
    let pick = shelves.keep("sunday-pick", json!([]), 1).await;
    let other = shelves.keep("reading-diary", json!([]), 2).await;
    let [pick, other] = [&pick, &other].map(|page| page["id"].as_str().unwrap().to_owned());
    shelves.stocked.run(
        "UPDATE helper SET file=replace(file,'\"write\"','\"sing\"') WHERE id=?",
        [&other],
    );
    let listed = shelves.done("GET", PATH, Value::Null).await;
    let rows = listed["helpers"].as_array().unwrap();
    let row = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap();
    assert_eq!((rows.len(), &row(&pick)["state"]), (2, &json!("on")));
    let said = "WordPerch can’t show this one right now. It may need a newer version.";
    assert_eq!(
        (&row(&other)["state"], &row(&other)["line"], &row(&other)["name"]),
        (&json!("stopped"), &json!(said), &json!("Reading diary"))
    );
    let own = format!("{PATH}/{other}");
    let page = shelves.done("GET", &own, Value::Null).await;
    assert_eq!((&page["state"], &page["stopped"]), (&json!("stopped"), &json!(said)));
    let press = json!({ "operationId": format!("{OPERATION}3"), "rule": "pick" });
    shelves.done("POST", &format!("{PATH}/{pick}/press"), press).await;
    let home = shelves.done("GET", "home", Value::Null).await;
    assert_eq!(home["helpers"]["cards"][0]["id"], json!(pick), "{}", home["helpers"]);
    let (status, body) = shelves.ask("PATCH", &own, json!({ "onTv": true })).await;
    assert_eq!((status, &body["code"]), (503, &json!("helper_failed")));
    shelves.done("DELETE", &own, Value::Null).await;
    assert_eq!(shelves.count("helper"), 1);
}
