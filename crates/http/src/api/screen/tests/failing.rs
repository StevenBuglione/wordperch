use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::json;
use wordperch_plugins_api::host::PluginVideo;
use wordperch_video_api::{
    Description, Drawn, Failure, FilePlace, Item, Kind, Listed, Listing, Opened, Pending, Section, Source, Subtitled,
};

use super::super::index;
use super::super::rounds::Missed;
use super::world::{ANN, FILES, World};

#[derive(Debug)]
struct FailsOnce {
    failed: AtomicBool,
    how: Failure,
}

impl Source for FailsOnce {
    fn sections(&self) -> Pending<'_, Vec<Section>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn catalogue<'a>(&'a self, _: Option<&'a str>) -> Pending<'a, Listing> {
        Box::pin(async {
            if !self.failed.swap(true, Ordering::SeqCst) {
                return Err(self.how.clone());
            }
            let rows = vec![Listed {
                id: "tide".to_owned(),
                revision: "1".to_owned(),
            }];
            Ok(Listing { rows, after: None })
        })
    }

    fn items<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Item>> {
        let film = |id: &String| Item {
            id: id.clone(),
            revision: "1".to_owned(),
            kind: Kind::Film,
            title: "Tide".to_owned(),
            parent: None,
            number: None,
            clip: None,
            year: Some(2020),
            section: None,
            identifiers: Vec::new(),
            minimum_age: None,
            versions: Vec::new(),
        };
        Box::pin(async move { Ok(ids.iter().map(film).collect()) })
    }

    fn file<'a>(&'a self, _: &'a str, _: &'a str) -> Pending<'a, FilePlace> {
        Box::pin(async { Err(Failure::NotFound) })
    }

    fn details<'a>(&'a self, _: &'a [String]) -> Pending<'a, Vec<Description>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn artwork<'a>(&'a self, _: &'a [String]) -> Pending<'a, Vec<Drawn>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn subtitles<'a>(&'a self, _: &'a [String]) -> Pending<'a, Vec<Subtitled>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn open(&self, _: &FilePlace) -> Result<Opened, Failure> {
        Err(Failure::NotFound)
    }
}

#[tokio::test]
async fn a_source_that_fails_once_says_so_and_its_film_is_listed_at_the_next_look() {
    let world = Box::pin(World::new()).await;
    world.install().await;
    for (how, wait) in [(Failure::Unreachable, 0), (Failure::Busy(Some(40)), 40)] {
        let plugin = PluginVideo {
            id: FILES.to_owned(),
            name: "Films".to_owned(),
            source: Arc::new(FailsOnce {
                failed: AtomicBool::new(false),
                how,
            }),
        };
        world.db.execute("DELETE FROM video_items", []).unwrap();
        let missed = Missed {
            wait: Duration::from_secs(wait),
        };
        assert_eq!(index::look(Arc::clone(&world.api), plugin.clone()).await, Err(missed));
        assert_eq!(items(&world), 0);
        assert_eq!(index::look(Arc::clone(&world.api), plugin).await, Ok(()));
        assert_eq!(items(&world), 1);
    }
    let found = world.get(ANN, "admin/screen/films?words=tide").await;
    assert_eq!(found["films"][0]["title"], json!("Tide"));
}

fn items(world: &World) -> i64 {
    let count = "SELECT count(*) FROM video_items";
    world.db.query_row(count, [], |row| row.get(0)).unwrap()
}
