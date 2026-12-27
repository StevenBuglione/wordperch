use axum::Router;
use axum::extract::{Path as Asked, State};
use axum::http::{HeaderMap, StatusCode};

use super::*;
use crate::api::plugins::with_drafts;

const SAMPLE: &str = "hello-facts";
const CATALOGUE: &str = "https://catalogue.example.org";
const HOST: &str = "127.0.0.1";
const KEY: &str = "a-made-up-key";

type Heard = Arc<Mutex<Vec<(String, String)>>>;

async fn says(State(heard): State<Heard>, Asked(path): Asked<String>, headers: HeaderMap) -> (StatusCode, String) {
    let key = headers.get(header::AUTHORIZATION).and_then(|key| key.to_str().ok());
    heard
        .lock()
        .unwrap()
        .push((path.clone(), key.unwrap_or_default().to_owned()));
    let answer = match path.as_str() {
        "sample/isbn/9780306406157" => json!({ "isbn": ISBN, "work": "w1", "cover": null }),
        "sample/works/w1" => json!({
            "id": "w1", "title": "The Lantern Road", "firstPublished": 1861, "form": "Novel", "wikidata": "Q42",
            "authors": [{ "id": "7", "name": "Mara Ellison" }],
        }),
        _ => return (StatusCode::NOT_FOUND, String::new()),
    };
    (StatusCode::OK, answer.to_string())
}

async fn catalogue() -> (String, Heard) {
    let heard = Heard::default();
    let app = Router::new()
        .route("/{*path}", axum::routing::get(says))
        .with_state(Arc::clone(&heard));
    let listener = tokio::net::TcpListener::bind((HOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(tokio::spawn(async move { axum::serve(listener, app).await }));
    let address = format!("http://{HOST}:{port:05}/sample");
    assert_eq!(
        address.len(),
        CATALOGUE.len(),
        "it takes the place of the sample's address"
    );
    (address, heard)
}

fn sample_asking(address: &str) -> Vec<u8> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/samples/hello-facts");
    let mut package = std::fs::read(folder.join("hello-facts.wasm")).unwrap();
    let places: Vec<usize> = package
        .windows(CATALOGUE.len())
        .enumerate()
        .filter(|(_, bytes)| *bytes == CATALOGUE.as_bytes())
        .map(|(at, _)| at)
        .collect();
    let [place] = places[..] else {
        panic!("the sample names its catalogue {} times", places.len());
    };
    package[place..place + CATALOGUE.len()].copy_from_slice(address.as_bytes());
    let manifest = std::fs::read_to_string(folder.join("plugin.json")).unwrap();
    wordperch_plugins::package::with_manifest(&package, &manifest.replace("catalogue.example.org", HOST))
}

async fn with_the_sample(address: &str) -> Home {
    let mut home = Home::new().await;
    let server = Arc::get_mut(&mut home.house.server).unwrap();
    server.config.upkeep.outside_sources = true;
    Box::pin(with_drafts(&home.house.server)).await;
    let host = home.house.server.plugin_host().await.unwrap();
    host.set_developer(true).await.unwrap();
    let sample = host.install(sample_asking(address).into()).await.unwrap();
    let key = [("token".to_owned(), KEY.to_owned())];
    host.configure(SAMPLE, &key).await.unwrap();
    let owner = home.house.owner.clone();
    let agreed = json!({ "permissions": sample.permissions });
    let path = format!("admin/plugins/{SAMPLE}/approve");
    let approved = home.house.call("POST", &path, &owner, agreed).await;
    assert_eq!(approved.status, 200, "{}", approved.body);
    home
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_sample_from_the_guide_brings_an_identifier_and_a_field_the_server_never_heard_of() {
    let (address, heard) = catalogue().await;
    let home = with_the_sample(&address).await;
    let item = home.add(&home.bea, "a.epub", &with_isbn()).await;
    home.looks().await;
    assert_eq!(home.now(&home.bea, &item).await["lookup"], lookup("certain", false));
    let key = format!("Bearer {KEY}");
    assert_eq!(
        *heard.lock().unwrap(),
        [
            (format!("sample/isbn/{ISBN}"), key.clone()),
            ("sample/works/w1".to_owned(), key)
        ]
    );

    let details = home.details(&home.bea, &item).await;
    let link = format!("{}/works/w1", address.replace("http:", "https:"));
    let source = json!({ "kind": "source", "id": SAMPLE, "name": "Hello Facts", "link": link });
    assert_eq!(
        *field(&details, "Form"),
        json!({ "field": "Form", "value": "Novel", "source": source, "editable": false })
    );
    let numbers = details["identifiers"].as_array().unwrap();
    for (kind, value) in [("hello-work", "w1"), ("wikidata", "Q42")] {
        let number = json!({ "kind": kind, "value": value, "source": source });
        assert!(numbers.contains(&number), "{number} in {numbers:?}");
    }
}
