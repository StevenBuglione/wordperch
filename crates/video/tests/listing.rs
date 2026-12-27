#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use wordperch_video::Video;
use wordperch_video_api::{
    ClipKind, Description, Drawn, Failure, FilePlace, Index, Item, Kind, Listed, Listing, Opened, Pending, Section,
    Source, Subtitled, Version,
};

type Rows = Vec<(&'static str, &'static str)>;

#[derive(Debug, Default)]
struct Shelf {
    pages: Vec<Rows>,
    gone: Vec<&'static str>,
    circles: bool,
    asked: AtomicUsize,
}

fn trailer(id: &str) -> Item {
    Item {
        id: id.to_owned(),
        revision: "1".to_owned(),
        kind: Kind::Clip,
        title: "Trailer".to_owned(),
        parent: None,
        number: None,
        clip: Some(ClipKind::Trailer),
        year: None,
        section: None,
        identifiers: Vec::new(),
        minimum_age: None,
        versions: vec![Version {
            id: "file".to_owned(),
            file: true,
        }],
    }
}

impl Source for Shelf {
    fn sections(&self) -> Pending<'_, Vec<Section>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn catalogue<'a>(&'a self, after: Option<&'a str>) -> Pending<'a, Listing> {
        Box::pin(async move {
            let at: usize = after.map_or(0, |after| after.parse().unwrap());
            let page = self.pages.get(at).ok_or(Failure::Unreachable)?;
            let last = at + 1 == self.pages.len();
            Ok(Listing {
                rows: page
                    .iter()
                    .map(|(id, revision)| Listed {
                        id: (*id).to_owned(),
                        revision: (*revision).to_owned(),
                    })
                    .collect(),
                after: (!last || self.circles).then(|| if last { "0".to_owned() } else { (at + 1).to_string() }),
            })
        })
    }

    fn items<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Item>> {
        self.asked.fetch_add(ids.len(), Ordering::SeqCst);
        Box::pin(async move {
            let there = ids.iter().filter(|id| !self.gone.contains(&id.as_str()));
            Ok(there.map(|id| trailer(id)).collect())
        })
    }

    fn details<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Description>> {
        Box::pin(async move {
            let told = |id: &String| Description {
                id: id.clone(),
                summary: Some(format!("About {id}")),
                genres: Vec::new(),
            };
            Ok(ids.iter().map(told).collect())
        })
    }

    fn artwork<'a>(&'a self, _: &'a [String]) -> Pending<'a, Vec<Drawn>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn subtitles<'a>(&'a self, _: &'a [String]) -> Pending<'a, Vec<Subtitled>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn file<'a>(&'a self, item: &'a str, _: &'a str) -> Pending<'a, FilePlace> {
        Box::pin(async move {
            Ok(FilePlace {
                folder: "folder".to_owned(),
                path: format!("{item}.mp4"),
                stamp: "1".to_owned(),
            })
        })
    }

    fn open(&self, _: &FilePlace) -> Result<Opened, Failure> {
        Err(Failure::NotFound)
    }
}

fn known(rows: &[(&str, &str)]) -> BTreeMap<String, String> {
    rows.iter()
        .map(|(id, rev)| ((*id).to_owned(), (*rev).to_owned()))
        .collect()
}

#[tokio::test]
async fn only_what_changed_is_asked_for() {
    let shelf = Shelf {
        pages: vec![vec![("a", "1"), ("b", "2")], vec![("c", "1"), ("d", "1")]],
        gone: vec!["d"],
        ..Shelf::default()
    };
    let known = known(&[("a", "1"), ("b", "1"), ("d", "0"), ("old", "1")]);
    let changes = Video::gather(&shelf, &known).await.unwrap();
    let read: Vec<&str> = changes.changed.iter().map(|entry| entry.item.id.as_str()).collect();
    assert_eq!(read, ["b", "c"]);
    assert_eq!(changes.changed[0].files[0].place.path, "b.mp4");
    let told = changes.changed[0].description.as_ref().unwrap();
    assert_eq!(told.summary.as_deref(), Some("About b"));
    assert_eq!(changes.gone, ["d", "old"]);
    assert_eq!(shelf.asked.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn a_list_that_breaks_off_or_never_ends_takes_nothing_away() {
    let known = known(&[("a", "1")]);
    let broken = Shelf::default();
    assert_eq!(Video::gather(&broken, &known).await, Err(Failure::Unreachable));
    let circles = Shelf {
        pages: vec![vec![("a", "1")], vec![("b", "1")]],
        circles: true,
        ..Shelf::default()
    };
    assert!(matches!(Video::gather(&circles, &known).await, Err(Failure::Failed(_))));
}
