use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use super::data::{self, Account, Series};
use crate::registry::base64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Unavailable,
    Contract,
}

impl Refusal {
    #[must_use]
    pub const fn wire(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::Contract => "contract",
        }
    }
}

#[derive(Debug, Default)]
pub struct ContractUpstream {
    offline: AtomicBool,
}

impl ContractUpstream {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_offline(&self, offline: bool) {
        self.offline.store(offline, Ordering::SeqCst);
    }

    fn reach(&self) -> Result<(), Refusal> {
        if self.offline.load(Ordering::SeqCst) {
            Err(Refusal::Unavailable)
        } else {
            Ok(())
        }
    }

    pub fn call(&self, op: &str, input: &Value) -> Result<Value, Refusal> {
        let text = |key: &str| input[key].as_str().ok_or(Refusal::Contract);
        if op == "account" {
            let found = data::account(text("credential")?);
            self.reach()?;
            return Ok(found.map_or(Value::Null, |a| account_json(&a)));
        }
        if op == "installation" {
            self.reach()?;
            return Ok(json!({"id": data::INSTALL_ID, "version": data::VERSION}));
        }
        let account = contract_account(&input["account"]).ok_or(Refusal::Contract)?;
        self.reach()?;
        let visible = data::visible(&account);
        Ok(match op {
            "sections" => Value::from(
                data::SECTIONS
                    .iter()
                    .filter(|s| account.sections.contains(&s.id))
                    .map(|s| json!({"id": s.id.to_string(), "name": s.name}))
                    .collect::<Vec<_>>(),
            ),
            "series" => Value::from(visible.iter().map(series_json).collect::<Vec<_>>()),
            "collections" => Value::from(
                data::COLLECTIONS
                    .iter()
                    .map(|c| {
                        let series: Vec<String> = c.series.iter().map(ToString::to_string).collect();
                        json!({"id": c.id.to_string(), "title": c.title, "series": series})
                    })
                    .collect::<Vec<_>>(),
            ),
            "cover" => {
                let wanted = text("series")?;
                visible
                    .iter()
                    .find(|s| s.id.to_string() == wanted)
                    .map_or(Value::Null, |s| json!({"type": "image/png", "bytes": base64(&s.cover)}))
            }
            "file" => self
                .open(&input["account"], text("book")?)
                .map_or(Value::Null, |bytes| json!({"size": bytes.len()})),
            "position" => {
                let book = text("book")?;
                data::PROGRESS
                    .iter()
                    .find(|p| p.account == account.id && p.book.to_string() == book)
                    .map_or(
                        Value::Null,
                        |p| json!({"section": p.section, "anchor": p.anchor, "updatedAt": p.updated}),
                    )
            }
            _ => return Err(Refusal::Contract),
        })
    }

    #[must_use]
    pub fn open(&self, account: &Value, book: &str) -> Option<Vec<u8>> {
        let account = contract_account(account)?;
        let (series, b) = data::book_of(book.parse().ok()?)?;
        data::visible(&account)
            .iter()
            .any(|s| s.id == series.id)
            .then_some(b.content)
    }
}

fn contract_account(value: &Value) -> Option<Account> {
    let id = value["id"].as_str()?;
    data::ACCOUNTS.into_iter().find(|a| a.id.to_string() == id)
}

fn account_json(a: &Account) -> Value {
    json!({
        "id": a.id.to_string(), "name": a.name, "createdAt": a.created, "administrator": a.administrator,
        "canDownload": a.can_download, "ageLimit": a.age_limit,
    })
}

fn series_json(s: &Series) -> Value {
    let books: Vec<Value> = s
        .books
        .iter()
        .map(|b| {
            json!({
                "id": b.id.to_string(), "title": b.title, "number": b.number, "pages": b.pages, "words": b.words,
                "isbn": b.isbn, "released": b.released, "language": "en",
            })
        })
        .collect();
    json!({
        "id": s.id.to_string(), "section": s.section.to_string(), "name": s.name, "createdAt": s.created,
        "revision": s.revision, "ageRating": s.age_rating,
        "author": {"id": s.author.id.to_string(), "name": s.author.name},
        "genres": s.genres, "summary": s.summary, "books": books,
    })
}
