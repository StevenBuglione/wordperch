//! What library setup asks Kavita (Kotlin `KavitaLibraryProvider.installation`, `libraries` and `series`): who the
//! owner's key belongs to and its installation, the libraries it sees, and a first page of series for the Preview.

use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;

use super::{Failure, Kavita, is_kotlin_whitespace, reply, reply_with_header};

/// The installation behind a key (`LibraryInstallation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    /// Kavita's installation ID, read only with an administrator's key.
    pub install_id: Option<String>,
    /// The version the account reports, as written (`v0.9.1.4` or `0.9.1.4`).
    pub version: String,
    pub administrator: bool,
}

/// What the key could see, for setup's Preview (`SetupFound`): library names, the number of series and a few titles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub libraries: Vec<String>,
    pub books: i32,
    pub titles: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstallationReply {
    install_id: String,
}

#[derive(Deserialize)]
struct Section {
    #[serde(rename = "id")]
    _id: i32,
    name: String,
}

#[derive(Deserialize)]
struct SeriesRow {
    #[serde(rename = "id")]
    _id: i32,
    #[serde(rename = "libraryId")]
    _library: i32,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pagination {
    #[serde(rename = "totalPages")]
    _total_pages: i32,
    #[serde(default)]
    total_items: Option<i32>,
}

/// The newest series first, as the library's "Recently added" (`Kavita.series` without a filter).
const NEWEST: &str =
    r#"{"statements":[],"combination":1,"entityType":0,"sortOptions":{"sortField":2,"isAscending":false}}"#;

impl Kavita {
    /// The account `key` belongs to, checked as a reader's is, and its installation when it is an administrator's.
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn installation(&self, key: &str) -> Result<Installation, Failure> {
        let (account, _) = self.checked_account(key).await?;
        let administrator = account.roles.iter().any(|r| r == "Admin");
        let install_id = if administrator {
            Some(self.install_id(key).await?)
        } else {
            None
        };
        Ok(Installation {
            install_id,
            version: account.kavita_version,
            administrator,
        })
    }

    async fn install_id(&self, key: &str) -> Result<String, Failure> {
        let sent = self
            .http
            .get(self.endpoint("Server/server-info-slim"))
            .header("x-api-key", key)
            .send()
            .await;
        let id = reply::<InstallationReply>(sent).await?.install_id;
        let valid =
            (4..=128).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if valid {
            Ok(id)
        } else {
            Err(Failure("upstream_contract"))
        }
    }

    /// The names of the libraries `key` may read, in Kavita's order.
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn library_names(&self, key: &str) -> Result<Vec<String>, Failure> {
        let sent = self
            .http
            .get(self.endpoint("Library/libraries"))
            .header("x-api-key", key)
            .send()
            .await;
        let sections: Vec<Section> = reply(sent).await?;
        Ok(sections.into_iter().map(|s| s.name).collect())
    }

    /// One page of series, newest first: their titles and Kavita's total, when its `Pagination` header gives one.
    async fn newest(&self, key: &str, page: u32, size: u32) -> Result<(Vec<String>, Option<i32>), Failure> {
        let sent = self
            .http
            .post(format!(
                "{}?PageNumber={page}&PageSize={size}",
                self.endpoint("Series/v2")
            ))
            .header("x-api-key", key)
            .header(CONTENT_TYPE, "application/json")
            .body(NEWEST)
            .send()
            .await;
        let (rows, pagination): (Vec<SeriesRow>, _) = reply_with_header(sent, "Pagination").await?;
        let total = match pagination {
            Some(text) => serde_json::from_str::<Pagination>(&text)
                .map_err(|_| Failure("upstream_contract"))?
                .total_items
                .filter(|n| *n >= 0),
            None => None,
        };
        Ok((rows.into_iter().map(|r| book_title(&r.name)).collect(), total))
    }

    /// What `LibrarySetup.configure` shows the owner: the libraries, then (when there are any) the first six series.
    ///
    /// # Errors
    /// The library contract's code for what went wrong.
    pub async fn found(&self, key: &str) -> Result<Found, Failure> {
        let libraries = self.library_names(key).await?;
        if libraries.is_empty() {
            return Ok(Found {
                libraries,
                books: 0,
                titles: Vec::new(),
            });
        }
        let (titles, total) = self.newest(key, 1, 6).await?;
        Ok(Found {
            libraries,
            books: total.unwrap_or_else(|| i32::try_from(titles.len()).unwrap_or(i32::MAX)),
            titles: titles.into_iter().take(6).collect(),
        })
    }
}

/// Java's `\s`: ASCII whitespace only.
const fn java_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

/// Java's `\w`: ASCII letters, digits and `_`.
const fn java_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// A title as a reader would write it (`bookTitle`): no leading `(1999) `, and `Dune--The Heir` as `Dune: The Heir`.
/// A title that would be left blank stays as it was.
#[must_use]
pub fn book_title(name: &str) -> String {
    let titled = joined(without_year(name));
    if titled.chars().all(is_kotlin_whitespace) {
        name.to_owned()
    } else {
        titled
    }
}

/// `^\(\d{4}\)\s+` removed.
fn without_year(name: &str) -> &str {
    let b = name.as_bytes();
    if b.len() > 6 && b[0] == b'(' && b[1..5].iter().all(u8::is_ascii_digit) && b[5] == b')' && java_space(b[6]) {
        return name[6..].trim_start_matches(|c: char| c.is_ascii() && java_space(c as u8));
    }
    name
}

/// `(?<=\w)\s*-{2,}\s*(?=\w)` replaced by `: `, leftmost first, each match after the last.
fn joined(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut i) = (0, 1);
    while i < b.len() {
        if java_word(b[i - 1])
            && let Some(end) = dash_run(b, i)
        {
            out.push_str(&text[copied..i]);
            out.push_str(": ");
            copied = end;
            i = end;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// Where `\s*-{2,}\s*` starting at `start` ends, when a word character follows it.
fn dash_run(b: &[u8], start: usize) -> Option<usize> {
    let skip = |mut j: usize, f: fn(u8) -> bool| {
        while j < b.len() && f(b[j]) {
            j += 1;
        }
        j
    };
    let dashes = skip(start, java_space);
    let after = skip(dashes, |c| c == b'-');
    if after - dashes < 2 {
        return None;
    }
    let end = skip(after, java_space);
    (end < b.len() && java_word(b[end])).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_read_as_kotlins_book_title() {
        assert_eq!(book_title("(1999) Dune"), "Dune");
        assert_eq!(book_title("(1999)Dune"), "(1999)Dune");
        assert_eq!(book_title("Dune--The Heir"), "Dune: The Heir");
        assert_eq!(book_title("Dune  ---  The Heir -- Part 2"), "Dune: The Heir: Part 2");
        assert_eq!(book_title("Dune -- "), "Dune -- ");
        assert_eq!(book_title("é--b"), "é--b");
        assert_eq!(book_title("a-b"), "a-b");
        assert_eq!(book_title("(2001)   "), "(2001)   ");
        assert_eq!(book_title("x--y--z"), "x: y: z");
    }
}
