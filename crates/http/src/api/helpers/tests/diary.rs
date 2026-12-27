use serde_json::{Value, json};
use wordperch_store::now;

use super::{PATH, Shelves, ids, turned, words};

const DIARY: &str = "reading-diary";

impl Shelves {
    pub(super) fn printed(&self, book: &str) {
        let edition = format!("{book}-e");
        self.stocked.run(
            "INSERT INTO reading_edition VALUES(?1,?2,?1,'epub-text-v1')",
            [&edition, book],
        );
        for section in ["one", "two"] {
            self.stocked.run(
                "INSERT INTO reading_resource VALUES(?1,?2,?3,'h')",
                [edition.as_str(), section, &"word ".repeat(2_000)],
            );
        }
    }

    pub(super) fn highlights(&self, book: &str, nth: i64, quote: &str) {
        self.stocked.run(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at,updated_at)
             VALUES(?1||'-'||?3,?2,?1,?1||'-e','two',?3,?3+9,?4,'',?3,?3)",
            rusqlite::params![book, self.stocked.ada, nth, quote],
        );
    }

    fn turns_pages(&self, book: &str, session: &str) {
        for page in 0_i64..10 {
            for section in ["one", "two"] {
                self.stocked.run(
                    "INSERT INTO reading_checkpoint_receipt VALUES(?1,?2||?3||?4,?5||'-e',?3,?4*1000,0,1)",
                    rusqlite::params![self.stocked.ada, session, section, page, book],
                );
            }
        }
    }

    fn reads_through(&self, book: &str, session: &str) {
        for section in ["one", "two"] {
            for page in 0_i64..10 {
                self.stocked.run(
                    "INSERT INTO reading_checkpoint_receipt VALUES(?1,?2||?3||?4,?5||'-e',?3,?4*1000,0,1)",
                    rusqlite::params![self.stocked.ada, session, section, page, book],
                );
            }
        }
    }

    async fn with_a_diary(lines: i64) -> (Self, String) {
        let shelves = Self::new().await;
        shelves.printed("carmilla");
        for (nth, quote) in (1..).zip(["First.", "Second.", "Third.", "Last."]) {
            shelves.highlights("carmilla", nth, quote);
        }
        let page = shelves
            .keep(
                DIARY,
                json!([{ "place": "choices.lines", "value": lines.to_string() }]),
                1,
            )
            .await;
        let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
        (shelves, own)
    }

    pub(super) async fn finished(&self, own: &str, book: &str) -> Value {
        self.finishes(book);
        self.at(now()).await;
        self.done("GET", own, Value::Null).await
    }

    pub(super) async fn on_paper(&self, page: &Value) -> Vec<String> {
        let id = page["card"]["diary"]["page"].as_str().unwrap();
        let page = self.done("GET", &format!("me/notebook/pages/{id}"), Value::Null).await;
        let blocks = page["blocks"].as_array().unwrap().iter();
        blocks.map(|block| block["text"].as_str().unwrap().to_owned()).collect()
    }

    pub(super) async fn runs(&self, own: &str) -> Vec<Value> {
        let history = self.done("GET", &format!("{own}/history"), Value::Null).await;
        history["runs"].as_array().unwrap().clone()
    }
}

#[tokio::test]
async fn the_preview_shows_real_books_and_writes_nothing() {
    let shelves = Shelves::new().await;
    shelves.printed("carmilla");
    shelves.highlights("carmilla", 1, "First.");
    shelves.highlights("carmilla", 2, "Last.");
    for book in ["carmilla", "persuasion"] {
        shelves.stocked.finish(&shelves.stocked.ada, book, now());
    }
    let preview = shelves.preview(DIARY, json!([])).await;
    assert_eq!(
        words(&preview["sentences"][0]),
        "When you finish a book, it goes into your reading diary with the last line you highlighted."
    );
    assert_eq!(preview["title"], "Your last few books would look like this");
    let diary = &preview["card"]["diary"];
    let mut entries: Vec<(&str, usize)> = diary["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["book"]["id"].as_str().unwrap(),
                entry["lines"].as_array().unwrap().len(),
            )
        })
        .collect();
    entries.sort_unstable();
    assert_eq!(entries, [("carmilla", 1), ("persuasion", 0)]);
    assert_eq!(diary.get("page"), None);
    let options = turned(&preview, "choices.lines")["options"].as_array().unwrap().len();
    assert_eq!(options, 3);
    assert_eq!((shelves.count("notebook_page"), shelves.count("helper")), (0, 0));
}

#[tokio::test]
async fn each_finished_book_is_added_on_top_of_one_page() {
    let (shelves, own) = Shelves::with_a_diary(3).await;
    let first = shelves.finished(&own, "carmilla").await;
    let paper = shelves.on_paper(&first).await;
    assert_eq!(
        (paper[0].as_str(), &paper[2..]),
        ("carmilla", &["Second.", "Third.", "Last."].map(str::to_owned)[..])
    );
    let second = shelves.finished(&own, "persuasion").await;
    let paper = shelves.on_paper(&second).await;
    assert_eq!(
        (paper.len(), paper[0].as_str(), paper[2].as_str()),
        (7, "persuasion", "carmilla")
    );
    assert_eq!(shelves.count("notebook_page"), 1);
    assert_eq!(second["card"]["diary"]["entries"][0]["book"]["id"], "persuasion");
    assert_eq!(second["card"]["diary"]["entries"][0]["lines"], json!([]));
    assert_eq!(shelves.messages().await.len(), 0);
    let runs = shelves.runs(&own).await;
    assert_eq!((runs.len(), ids(&runs[0])), (2, vec!["persuasion"]));
}

#[tokio::test]
async fn marking_a_book_again_adds_nothing_and_reading_it_again_does() {
    let (shelves, own) = Shelves::with_a_diary(1).await;
    shelves.reads_through("carmilla", "a");
    let page = shelves.finished(&own, "carmilla").await;
    assert_eq!(shelves.on_paper(&page).await.len(), 3);
    let page = shelves.finished(&own, "carmilla").await;
    assert_eq!(
        (shelves.on_paper(&page).await.len(), shelves.runs(&own).await.len()),
        (3, 1)
    );
    shelves.turns_pages("carmilla", "b");
    let page = shelves.finished(&own, "carmilla").await;
    assert_eq!(shelves.on_paper(&page).await.len(), 3);
    shelves.reads_through("carmilla", "c");
    let page = shelves.finished(&own, "carmilla").await;
    assert_eq!(
        (shelves.on_paper(&page).await.len(), shelves.runs(&own).await.len()),
        (6, 2)
    );
}

#[tokio::test]
async fn taking_one_back_leaves_the_rest_and_never_what_the_reader_changed() {
    let (shelves, own) = Shelves::with_a_diary(1).await;
    shelves.finished(&own, "carmilla").await;
    let page = shelves.finished(&own, "persuasion").await;
    let runs = shelves.runs(&own).await;
    assert_eq!(
        (&runs[0]["undo"], &runs[1]["undo"]),
        (&json!("possible"), &json!("possible"))
    );
    let undo = |run: &Value| format!("{own}/runs/{}/undo", run["id"].as_str().unwrap());
    let left = shelves.done("POST", &undo(&runs[0]), json!({})).await;
    assert_eq!(shelves.on_paper(&left).await[0], "carmilla");
    assert_eq!(left["card"]["diary"]["entries"][0]["book"]["id"], "carmilla");
    shelves.stocked.run(
        "UPDATE notebook_block SET content_change='the-reader' WHERE id LIKE '%-line-1'",
        [],
    );
    let (status, body) = shelves.ask("POST", &undo(&runs[1]), json!({})).await;
    assert_eq!((status, &body["code"]), (409, &json!("helper_entry_changed")));
    assert_eq!(shelves.on_paper(&page).await.len(), 3);
    let again = shelves.finished(&own, "persuasion").await;
    assert_eq!(shelves.on_paper(&again).await.len(), 5);
}

#[tokio::test]
async fn once_its_page_is_deleted_it_pauses_says_so_once_and_starts_afresh_only_when_asked() {
    let (shelves, own) = Shelves::with_a_diary(1).await;
    shelves.finished(&own, "carmilla").await;
    shelves
        .stocked
        .run("UPDATE notebook_page SET deleted_at=unixepoch()*1000", []);
    let page = shelves.done("GET", &own, Value::Null).await;
    assert_eq!(page["state"], "paused");
    assert!(
        page["stopped"]
            .as_str()
            .unwrap()
            .starts_with("Its page isn’t in your notes")
    );
    let list = shelves.done("GET", PATH, Value::Null).await;
    assert_eq!(list["helpers"][0]["state"], "paused");
    shelves.finished(&own, "persuasion").await;
    shelves.finished(&own, "middlemarch").await;
    assert_eq!((shelves.count("notebook_page"), shelves.messages().await.len()), (1, 1));
    let on = shelves.done("PATCH", &own, json!({ "on": true })).await;
    assert_eq!((&on["state"], on.get("stopped")), (&json!("on"), None));
    let page = shelves.finished(&own, "the-time-machine").await;
    assert_eq!(shelves.on_paper(&page).await[0], "the time machine");
    assert_eq!(shelves.count("notebook_page"), 2);
}

#[tokio::test]
async fn a_paired_tv_shows_the_diary_like_any_other_page() {
    let (shelves, own) = Shelves::with_a_diary(1).await;
    let page = shelves.finished(&own, "carmilla").await;
    shelves.stocked.pair_a_tv();
    let (status, _) = shelves.ask("PATCH", &own, json!({ "onTv": true })).await;
    assert_eq!(status, 422, "it has no rule of its own");
    let id = page["card"]["diary"]["page"].as_str().unwrap();
    let (status, listed) = shelves.on_the_tv("GET", "display/me/notebook", Value::Null).await;
    assert_eq!((status, listed.to_string().contains(id)), (200, true));
}
