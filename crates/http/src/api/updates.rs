use std::cmp::Ordering;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Deserialize;
use wordperch_contract::types as t;
use wordperch_jobs_api::alerts::{Alerts as _, KnownRelease};
use wordperch_store::now;

use super::account::{Call, Private, Stop, finish, ok, owner};
use super::{Api, Upkeep};
use crate::Services;

const FIRST: Duration = Duration::from_mins(10);
const LOOK: Duration = Duration::from_hours(1);
const REST_AFTER_FAILURE: Duration = Duration::from_hours(6);
const EVERY: i64 = 86_400;
const CONNECT: Duration = Duration::from_secs(10);
const WAIT: Duration = Duration::from_secs(20);
const MAX_ANSWER: usize = 2 * 1024 * 1024;
const MAX_VERSION: usize = 40;
const AGENT: &str = "wordperch";

#[derive(Debug, Clone, Copy)]
pub(super) struct Route;

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    (*method == Method::GET && local == "admin/server-update").then_some(Route)
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let call = Call { parts, body };
    Ok(finish(Private::After, show(api, &call.parts).await))
}

async fn show<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    owner(api, parts).await?;
    let known = api.db(|store| store.read(|db| Ok(S::Jobs::release(db)?))).await?;
    Ok(ok(&shown(&api.config.upkeep, known)))
}

fn shown(upkeep: &Upkeep, known: Option<KnownRelease>) -> t::ServerUpdate {
    let newer = newer_release(upkeep, known.as_ref()).is_some();
    let known = known.filter(|_| upkeep.releases.is_some());
    t::ServerUpdate {
        current: upkeep.version.clone(),
        newer,
        checks: upkeep.releases.is_some(),
        checked_at: known.as_ref().map(|known| known.checked_at),
        notes: known.as_ref().and_then(|known| known.notes.clone()),
        latest: known.and_then(|known| known.version),
        install: upkeep.install,
    }
}

pub(super) fn newer_release(upkeep: &Upkeep, known: Option<&KnownRelease>) -> Option<String> {
    upkeep.releases.as_ref()?;
    let latest = known?.version.as_deref()?;
    let newer = Version::parse(latest)? > Version::parse(&upkeep.version)?;
    newer.then(|| latest.to_owned())
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let Some(address) = api.config.upkeep.releases.clone() else {
        return;
    };
    let api = Arc::clone(api);
    tokio::spawn(async move {
        tokio::time::sleep(FIRST).await;
        loop {
            let asked = look(&api, &address).await;
            tokio::time::sleep(if asked { LOOK } else { REST_AFTER_FAILURE }).await;
        }
    });
}

async fn look<S: Services>(api: &Arc<Api<S>>, address: &str) -> bool {
    let known = api.db(|store| store.read(|db| Ok(S::Jobs::release(db)?))).await;
    let fresh = known.is_ok_and(|known| known.is_some_and(|known| (0..EVERY).contains(&(now() - known.checked_at))));
    if fresh {
        return true;
    }
    let prereleases = Version::parse(&api.config.upkeep.version).is_some_and(|version| version.early());
    let Some(found) = ask(address, prereleases).await else {
        tracing::debug!("The newest WordPerch version could not be read");
        return false;
    };
    let kept = api
        .db(move |store| store.write(|tx| Ok(S::Jobs::keep_release(tx, &found)?)))
        .await;
    if kept.is_ok() {
        api.alerts.look();
    }
    kept.is_ok()
}

async fn ask(address: &str, prereleases: bool) -> Option<KnownRelease> {
    let mut answer = wordperch_net::client(CONNECT, WAIT)?
        .get(address)
        .header("user-agent", AGENT)
        .header("accept", "application/json")
        .send()
        .await
        .ok()?;
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Some(none());
    }
    if answer.status() != reqwest::StatusCode::OK {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.ok()? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_ANSWER {
            return None;
        }
    }
    newest(&body, prereleases)
}

fn none() -> KnownRelease {
    KnownRelease {
        version: None,
        notes: None,
        checked_at: now(),
    }
}

#[derive(Debug, Deserialize)]
struct Published {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

fn newest(body: &[u8], prereleases: bool) -> Option<KnownRelease> {
    let published: Vec<Published> = serde_json::from_slice(body).ok()?;
    let newest = published
        .into_iter()
        .filter(|release| !release.draft && release.tag_name.len() <= MAX_VERSION)
        .filter_map(|release| Some((Version::parse(&release.tag_name)?, release)))
        .filter(|(version, release)| prereleases || !(release.prerelease || version.tag.is_some()))
        .max_by(|(a, _), (b, _)| a.cmp(b));
    Some(newest.map_or_else(none, |(_, release)| KnownRelease {
        version: Some(plain(&release.tag_name).to_owned()),
        notes: Some(release.html_url).filter(|link| link.starts_with("https://")),
        checked_at: now(),
    }))
}

fn plain(tag: &str) -> &str {
    let tag = tag.trim();
    let tag = tag.strip_prefix("wordperch-").unwrap_or(tag);
    tag.strip_prefix('v').unwrap_or(tag)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    numbers: [u64; 3],
    tag: Option<Vec<Part>>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

impl Version {
    fn parse(text: &str) -> Option<Self> {
        let text = plain(text);
        let text = text.split_once('+').map_or(text, |(version, _)| version);
        let (numbers, tag) = text
            .split_once('-')
            .map_or((text, None), |(numbers, tag)| (numbers, Some(tag)));
        let mut parts = numbers.split('.').map(|part| part.parse::<u64>().ok());
        let numbers = [parts.next()??, parts.next()??, parts.next()??];
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            numbers,
            tag: tag.map(|tag| {
                tag.split('.')
                    .map(|part| part.parse().map_or_else(|_| Part::Word(part.to_owned()), Part::Number))
                    .collect()
            }),
        })
    }

    const fn early(&self) -> bool {
        self.tag.is_some() || self.numbers[0] == 0
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers
            .cmp(&other.numbers)
            .then_with(|| match (&self.tag, &other.tag) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    fn upkeep(version: &str) -> Upkeep {
        Upkeep {
            version: version.to_owned(),
            releases: Some("http://127.0.0.1:1/".to_owned()),
            ..Upkeep::default()
        }
    }

    fn known(version: &str) -> KnownRelease {
        KnownRelease {
            version: Some(version.to_owned()),
            notes: Some("https://example.test/notes".to_owned()),
            checked_at: 5,
        }
    }

    #[test]
    fn versions_are_ordered_as_their_authors_meant() {
        let ordered = [
            "0.9.9",
            "v1.0.0-beta.2",
            "1.0.0-beta.10",
            "1.0.0-rc.1",
            "1.0.0",
            "wordperch-v1.0.1",
            "1.10.0",
        ];
        for pair in ordered.windows(2) {
            assert!(
                Version::parse(pair[0]).unwrap() < Version::parse(pair[1]).unwrap(),
                "{pair:?}"
            );
        }
        assert_eq!(Version::parse("1.0.0+build.5"), Version::parse("v1.0.0"));
        for odd in ["", "dev", "1.0", "1.0.0.0", "1.x.0", "nightly-2026"] {
            assert_eq!(Version::parse(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_newer_version_is_told_and_an_older_same_or_unknown_one_is_not() {
        let newer = |current: &str, latest: &str| newer_release(&upkeep(current), Some(&known(latest)));
        assert_eq!(newer("1.0.0", "1.1.0").as_deref(), Some("1.1.0"));
        assert_eq!(newer("1.1.0", "1.1.0"), None);
        assert_eq!(newer("1.2.0", "1.1.0"), None);
        assert_eq!(newer("dev", "1.1.0"), None);
        assert_eq!(newer_release(&upkeep("1.0.0"), None), None);
        let off = Upkeep {
            releases: None,
            ..upkeep("1.0.0")
        };
        assert_eq!(newer_release(&off, Some(&known("1.1.0"))), None);
        let shown = shown(&off, Some(known("1.1.0")));
        assert_eq!((shown.latest, shown.newer, shown.checks), (None, false, false));
    }

    #[test]
    fn the_newest_published_version_is_chosen() {
        let body = br#"[
            {"tag_name":"v2.0.0","html_url":"https://example.test/2","draft":true},
            {"tag_name":"v1.3.0-beta.1","html_url":"https://example.test/b","prerelease":true},
            {"tag_name":"v1.1.0","html_url":"https://example.test/1.1"},
            {"tag_name":"v1.2.0","html_url":"javascript:alert(1)"},
            {"tag_name":"something","html_url":"https://example.test/x"}
        ]"#;
        let stable = newest(body, false).unwrap();
        assert_eq!((stable.version.as_deref(), stable.notes), (Some("1.2.0"), None));
        let early = newest(body, true).unwrap();
        assert_eq!(early.version.as_deref(), Some("1.3.0-beta.1"));
        assert_eq!(newest(b"[]", true).unwrap().version, None);
        assert!(newest(b"{\"message\":\"slow down\"}", true).is_none());
    }

    async fn answering(status: &'static str, body: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/releases", listener.local_addr().unwrap());
        let asked = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut asked = Vec::new();
            while !asked.ends_with(b"\r\n\r\n") {
                asked.push(socket.read_u8().await.unwrap());
            }
            let answer = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
            String::from_utf8(asked).unwrap()
        });
        (address, asked)
    }

    #[tokio::test]
    async fn asking_says_nothing_about_this_server() {
        let (address, asked) = answering(
            "200 OK",
            r#"[{"tag_name":"v1.2.0","html_url":"https://example.test/n"}]"#,
        )
        .await;
        assert_eq!(ask(&address, false).await.unwrap().version.as_deref(), Some("1.2.0"));
        let asked = asked.await.unwrap();
        let mut names: Vec<&str> = asked
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(':').map(|(name, _)| name))
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["accept", "host", "user-agent"], "{asked}");
        assert!(asked.contains("user-agent: wordperch\r\n"), "{asked}");
    }

    #[tokio::test]
    async fn nothing_published_is_an_answer_and_a_refusal_is_not() {
        let (address, _asked) = answering("404 Not Found", "{}").await;
        assert_eq!(ask(&address, false).await.unwrap().version, None);
        let (address, _asked) = answering("403 Forbidden", "{}").await;
        assert!(ask(&address, false).await.is_none());
        assert!(ask("http://127.0.0.1:1/", false).await.is_none());
    }
}
