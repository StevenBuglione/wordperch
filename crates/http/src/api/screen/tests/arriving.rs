use std::time::Duration;

use serde_json::{Value, json};

use super::super::index;
use super::world::{ANN, World};

const SHIPPED: &str = "wordperch-video-files";
const SOON: Duration = Duration::from_secs(20);

struct Server(World);

impl Server {
    async fn watching() -> Self {
        let world = Box::pin(World::new()).await;
        world.install_from(SHIPPED, "shelf/wordperch-video-files.wasm").await;
        index::spawn(&world.api);
        let server = Self(world);
        server.until("the first look at what is there", Self::looked).await;
        server
    }

    fn looked(&self) -> bool {
        let looked = "SELECT count(*) FROM video_sources WHERE synced_at IS NOT NULL";
        self.0.db.query_row(looked, [], |row| row.get::<_, i64>(0)).unwrap() > 0
    }

    async fn until(&self, what: &str, done: impl Fn(&Self) -> bool) {
        let ended = tokio::time::timeout(SOON, async {
            while !done(self) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        assert!(ended.await.is_ok(), "{what} took more than {SOON:?}");
    }

    async fn shows(&self, wanted: &[&str]) {
        let ended = tokio::time::timeout(SOON, async {
            while self.titles().await != wanted {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        let shown = ended.await.is_ok();
        assert!(shown, "{:?} instead of {wanted:?} after {SOON:?}", self.titles().await);
    }

    async fn titles(&self) -> Vec<String> {
        let answer = self.0.get(ANN, "me/video").await;
        let works = answer["works"].as_array().unwrap().iter();
        works.map(|work| work["title"].as_str().unwrap().to_owned()).collect()
    }

    fn put(&self, folder: &str, film: &str) {
        let folder = self.0.api.config.shared.join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(film), film).unwrap();
    }

    async fn choose(&self, folder: &str) -> Value {
        let path = format!("admin/plugins/{SHIPPED}/folders");
        self.0.ok(ANN, "POST", &path, &json!({"directory": folder})).await
    }
}

#[tokio::test]
async fn films_are_listed_seconds_after_their_folder_is_added_looked_at_again_or_removed() {
    let server = Server::watching().await;
    server.put("Films", "Tide (2020).mp4");
    server.put("More", "Anchor (1999).mp4");
    assert_eq!(server.titles().await, Vec::<String>::new());

    server.choose("Films").await;
    server.shows(&["Tide"]).await;
    let added = server.choose("More").await;
    server.shows(&["Anchor", "Tide"]).await;

    server.put("Films", "Lantern (2011).mp4");
    let look = format!("admin/plugins/{SHIPPED}/look");
    server.0.ok(ANN, "POST", &look, &Value::Null).await;
    server.shows(&["Anchor", "Lantern", "Tide"]).await;

    let folders = added["folders"].as_array().unwrap().iter();
    let mut more = folders.filter(|folder| folder["directory"] == "More");
    let more = more.next().unwrap()["id"].as_str().unwrap();
    let path = format!("admin/plugins/{SHIPPED}/folders/{more}");
    server.0.ok(ANN, "DELETE", &path, &Value::Null).await;
    server.shows(&["Lantern", "Tide"]).await;
}
