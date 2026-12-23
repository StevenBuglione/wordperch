use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context as _;
use clap::ValueEnum;
use flate2::Compression;
use flate2::write::GzEncoder;
use reqwest::Method;
use serde::Serialize;
use serde_json::{Value, json};
use wordperch_testkit::large::{KEYS, LargeKavita, Library};

use crate::client::{As, Client};
use crate::contract::Contract;
use crate::json::Lookup as _;
use crate::load::{Latency, latency};

const DEEP_PAGES: usize = 40;
const STARTED_BOOKS: usize = 5;
const PACKED_TIMES: usize = 15;
const LEVELS: [u32; 6] = [1, 2, 3, 4, 6, 9];
const QUERIES: [&str; 10] = [
    "lantern",
    "the lantern kestrel",
    "mer",
    "marlow",
    "ada quint",
    "ночь",
    "灯台",
    "ete",
    "lantren",
    "zzqxv",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Path {
    Home,
    Catalog,
    Search,
    Resume,
}

impl Path {
    pub const ALL: [Self; 4] = [Self::Home, Self::Catalog, Self::Search, Self::Resume];

    #[must_use]
    pub const fn budget_ms(self) -> f64 {
        match self {
            Self::Home => 300.0,
            Self::Catalog => 150.0,
            Self::Search => 200.0,
            Self::Resume => 100.0,
        }
    }
}

pub fn stand_in(books: usize, seed: u64, ready: impl FnOnce(&Value) -> std::io::Result<()>) -> anyhow::Result<()> {
    let library = Library::generate(books, seed);
    let series = library.listed().count();
    let kavita = LargeKavita::start(library)?;
    ready(&json!({"base": kavita.base(), "books": books, "series": series, "keys": KEYS}))?;
    std::io::stdin().read_to_end(&mut Vec::new())?;
    Ok(())
}

struct Ask {
    name: String,
    calls: Vec<(Method, String)>,
}

impl Ask {
    fn read(target: String) -> Self {
        Self {
            name: target.clone(),
            calls: vec![(Method::GET, target)],
        }
    }
}

#[derive(Debug)]
pub struct Visit<'a> {
    pub origin: &'a str,
    pub cookie: &'a str,
    pub contract: &'a Arc<Contract>,
}

impl Visit<'_> {
    fn asks(&self, path: Path) -> anyhow::Result<Vec<Ask>> {
        let client = Client::lean_json(self.origin, Arc::clone(self.contract))?;
        match path {
            Path::Home => Ok(vec![Ask::read("/api/v2/home?utcOffset=0&wpm=240".into())]),
            Path::Catalog => self.pages(&client),
            Path::Search => Ok(QUERIES
                .iter()
                .map(|q| Ask::read(format!("/api/v2/search?query={}", encoded(q))))
                .collect()),
            Path::Resume => self.started(&client),
        }
    }

    fn pages(&self, client: &Client) -> anyhow::Result<Vec<Ask>> {
        let mut asks = Vec::new();
        for list in [
            "books?sort=added",
            "books?sort=title",
            "books?sort=author",
            "books?sort=added&status=unread",
            "books?sort=title&status=finished",
            "series",
            "authors",
        ] {
            asks.extend(self.pages_of(client, list)?);
        }
        Ok(asks)
    }

    fn pages_of(&self, client: &Client, list: &str) -> anyhow::Result<Vec<Ask>> {
        let first = format!("/api/v2/{list}");
        let (mut asks, mut target) = (Vec::new(), first.clone());
        for page in 0..=DEEP_PAGES {
            if [0, 1, DEEP_PAGES].contains(&page) {
                asks.push(Ask {
                    name: format!("{list} page {}", page + 1),
                    calls: vec![(Method::GET, target.clone())],
                });
            }
            let reply = client.get(As::Cookie(self.cookie), &target)?.expect(200)?;
            let Some(cursor) = reply.json()?.at("nextCursor").as_str() else {
                break;
            };
            target = format!("{first}&cursor={}", encoded(cursor));
        }
        Ok(asks)
    }

    fn started(&self, client: &Client) -> anyhow::Result<Vec<Ask>> {
        let reading = client
            .get(As::Cookie(self.cookie), "/api/v2/books?status=reading")?
            .expect(200)?;
        let books: Vec<String> = reading
            .json()?
            .at("books")
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| b.at("id").as_str().map(str::to_owned))
            .take(STARTED_BOOKS)
            .collect();
        anyhow::ensure!(books.len() == STARTED_BOOKS, "the reader has too few started books");
        books
            .iter()
            .enumerate()
            .map(|(n, book)| {
                let prepare = format!("/api/v2/books/{book}/prepare");
                let copy = client
                    .send(Method::POST, As::Cookie(self.cookie), &prepare, None, &[])?
                    .expect(200)?;
                let edition = copy.json()?.at("editionId").as_str().context("no edition")?;
                Ok(Ask {
                    name: format!("started book {}", n + 1),
                    calls: vec![
                        (Method::POST, prepare.clone()),
                        (Method::GET, format!("/api/v2/editions/{edition}/progress")),
                    ],
                })
            })
            .collect()
    }

    fn perform(&self, client: &Client, ask: &Ask) -> anyhow::Result<f64> {
        let start = Instant::now();
        for (method, target) in &ask.calls {
            let reply = client.send(method.clone(), As::Cookie(self.cookie), target, None, &[])?;
            anyhow::ensure!(reply.status == 200, "{} answered {}", ask.name, reply.status);
        }
        Ok(start.elapsed().as_secs_f64() * 1000.0)
    }

    pub fn replay(&self, path: Path, passes: usize) -> anyhow::Result<usize> {
        let asks = self.asks(path)?;
        let client = Client::lean(self.origin, Arc::clone(self.contract))?;
        for _ in 0..passes {
            for ask in &asks {
                self.perform(&client, ask)?;
            }
        }
        Ok(asks.len() * passes)
    }

    pub fn sizes(&self) -> anyhow::Result<BTreeMap<String, Size>> {
        let client = reqwest::blocking::Client::builder().no_proxy().build()?;
        let mut sizes = BTreeMap::new();
        let mut asks = Vec::new();
        for path in Path::ALL {
            asks.extend(self.asks(path)?);
        }
        for ask in asks {
            let (_, target) = ask.calls.last().context("a request")?;
            sizes.insert(ask.name.clone(), self.size(&client, target)?);
        }
        Ok(sizes)
    }

    fn size(&self, client: &reqwest::blocking::Client, target: &str) -> anyhow::Result<Size> {
        let body = |encoding| {
            let asked = client.get(format!("{}{target}", self.origin));
            let asked = asked.header("cookie", self.cookie).header("accept-encoding", encoding);
            asked.send()?.error_for_status()?.bytes()
        };
        let plain = body("identity")?;
        Ok(Size {
            plain: plain.len(),
            sent: body("gzip")?.len(),
            levels: LEVELS
                .into_iter()
                .map(|level| Ok((level, Packed::at(level, &plain)?)))
                .collect::<anyhow::Result<_>>()?,
        })
    }

    pub fn measure(&self, passes: usize) -> anyhow::Result<BTreeMap<Path, Measured>> {
        let mut asks = Vec::new();
        for path in Path::ALL {
            asks.push((path, self.asks(path)?));
        }
        let client = Client::lean(self.origin, Arc::clone(self.contract))?;
        let longest = asks.iter().map(|(_, list)| list.len()).max().unwrap_or(0);
        let mut taken: BTreeMap<(Path, &str), Vec<f64>> = BTreeMap::new();
        let turns: Vec<(Path, &Ask)> = (0..longest)
            .flat_map(|turn| {
                asks.iter()
                    .filter_map(move |(p, list)| Some((*p, list.get(turn % list.len())?)))
            })
            .collect();
        for (_, ask) in &turns {
            self.perform(&client, ask)?;
        }
        for _ in 0..passes {
            for (path, ask) in &turns {
                let ms = self.perform(&client, ask)?;
                taken.entry((*path, &ask.name)).or_default().push(ms);
            }
        }
        Ok(Path::ALL
            .into_iter()
            .map(|path| (path, Measured::of(path, &taken)))
            .collect())
    }
}

#[derive(Debug, Serialize)]
pub struct Size {
    pub plain: usize,
    pub sent: usize,
    pub levels: BTreeMap<u32, Packed>,
}

#[derive(Debug, Serialize)]
pub struct Packed {
    pub bytes: usize,
    pub ms: f64,
}

impl Packed {
    fn at(level: u32, plain: &[u8]) -> anyhow::Result<Self> {
        let (mut bytes, mut ms) = (0, f64::INFINITY);
        for _ in 0..PACKED_TIMES {
            let start = Instant::now();
            let mut packed = GzEncoder::new(Vec::with_capacity(plain.len() / 3), Compression::new(level));
            packed.write_all(plain)?;
            bytes = packed.finish()?.len();
            ms = ms.min(start.elapsed().as_secs_f64() * 1000.0);
        }
        Ok(Self { bytes, ms })
    }
}

#[derive(Debug, Serialize)]
pub struct Measured {
    pub budget_ms: f64,
    #[serde(flatten)]
    pub all: Latency,
    pub slowest: String,
    pub slowest_p95: f64,
}

impl Measured {
    fn of(path: Path, taken: &BTreeMap<(Path, &str), Vec<f64>>) -> Self {
        let of_path = taken.iter().filter(|((p, _), _)| *p == path);
        let mut all: Vec<f64> = of_path.clone().flat_map(|(_, ms)| ms.iter().copied()).collect();
        let (slowest, slowest_p95) = of_path
            .map(|((_, name), ms)| ((*name).to_owned(), latency(&mut ms.clone()).p95))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or_default();
        Self {
            budget_ms: path.budget_ms(),
            all: latency(&mut all),
            slowest,
            slowest_p95,
        }
    }

    #[must_use]
    pub fn within_budget(&self) -> bool {
        self.slowest_p95 <= self.budget_ms
    }
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Measured, Path};
    use std::collections::BTreeMap;

    #[test]
    fn one_slow_request_puts_its_path_over_budget() {
        let mut taken = BTreeMap::new();
        for n in 0..30 {
            taken.insert((Path::Search, ["a", "b", "c"][n % 3]), vec![5.0; 40]);
        }
        assert!(Measured::of(Path::Search, &taken).within_budget());
        taken.insert((Path::Search, "slow"), vec![250.0; 3]);
        let shown = Measured::of(Path::Search, &taken);
        assert!(shown.all.p95 < 200.0, "the pooled p95 hides it");
        assert_eq!(shown.slowest, "slow");
        assert!(!shown.within_budget());
    }
}
