//! The synthetic library every provider is tested against (Kotlin `ContractLibrary` and `ContractIds`). A provider's
//! test serves exactly this: the in-memory provider reads it directly, and a stand-in upstream (such as
//! [`super::FakeKavita`]) translates it into that library's own API. All names and text are invented.

use sha2::{Digest, Sha256};

/// How a provider under test spells the library's IDs (`ContractIds`). Kavita's are numbers; a folder library's are
/// names. The contract runs with both (#90).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractIds {
    /// "10", as Kavita names things.
    Numbers,
    /// "item-α10": never a number, and not ASCII.
    Text,
}

impl ContractIds {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Numbers => "",
            Self::Text => "item-α",
        }
    }

    #[must_use]
    pub fn of(self, n: i32) -> String {
        format!("{}{n}", self.prefix())
    }

    /// The number `id` spells, when it spells one exactly as [`ContractIds::of`] would.
    #[must_use]
    pub fn parse(self, id: &str) -> Option<i32> {
        let n: i32 = id.strip_prefix(self.prefix())?.parse().ok()?;
        (self.of(n) == id).then_some(n)
    }
}

/// An account on the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: i32,
    pub name: &'static str,
    pub secret: &'static str,
    pub created: &'static str,
    pub administrator: bool,
    pub can_download: bool,
    pub sections: &'static [i32],
    pub age_limit: Option<i32>,
    /// The username and password `secret` can be exchanged for, if any.
    pub password: Option<(&'static str, &'static str)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    pub id: i32,
    pub name: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    pub id: i32,
    pub name: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: i32,
    pub title: &'static str,
    pub number: Option<f64>,
    pub pages: i32,
    pub words: i64,
    pub isbn: Option<String>,
    pub content: Vec<u8>,
    pub released: &'static str,
}

impl Book {
    /// The SHA-256 of [`Book::content`], lowercase hex.
    #[must_use]
    pub fn sha256(&self) -> String {
        hex(&Sha256::digest(&self.content))
    }
}

/// Lowercase hex, as SHA-256 receipts are written.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|b| [DIGITS[usize::from(b >> 4)], DIGITS[usize::from(b & 15)]])
        .map(char::from)
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub id: i32,
    pub section: i32,
    pub name: &'static str,
    pub created: &'static str,
    pub revision: &'static str,
    pub age_rating: i32,
    pub author: Person,
    pub genres: &'static [&'static str],
    pub summary: &'static str,
    pub books: Vec<Book>,
    pub cover: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub id: i32,
    pub title: &'static str,
    pub series: &'static [i32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingList {
    pub id: i32,
    pub owner: i32,
    pub title: String,
    pub items: Vec<(i32, i32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub account: i32,
    pub book: i32,
    pub section: i32,
    pub anchor: Option<&'static str>,
    pub updated: &'static str,
}

pub const INSTALL_ID: &str = "contract-library-1";
pub const VERSION: &str = "0.9.1.4";
/// A credential no account has.
pub const UNKNOWN_SECRET: &str = "nobody-key-000000000000000000000000";

pub const SECTIONS: [Section; 2] = [Section { id: 1, name: "Fiction" }, Section { id: 2, name: "Archive" }];

pub const OWNER: Account = Account {
    id: 1,
    name: "owner",
    secret: "owner-key-0000000000000000000000001",
    created: "2026-01-02T03:04:05Z",
    administrator: true,
    can_download: true,
    sections: &[1, 2],
    age_limit: None,
    password: Some(("owner", "owner-password")),
};
pub const READER: Account = Account {
    id: 2,
    name: "ada",
    secret: "reader-key-000000000000000000000002",
    created: "2026-02-03T04:05:06Z",
    administrator: false,
    can_download: true,
    sections: &[1],
    age_limit: None,
    password: None,
};
/// Sees no series rated above 9, and may not download.
pub const RESTRICTED: Account = Account {
    id: 3,
    name: "kit",
    secret: "teen-key-00000000000000000000000003",
    created: "2026-03-04T05:06:07Z",
    administrator: false,
    can_download: false,
    sections: &[1, 2],
    age_limit: Some(9),
    password: None,
};
pub const ACCOUNTS: [Account; 3] = [OWNER, READER, RESTRICTED];

const MARA: Person = Person {
    id: 7,
    name: "Mara Quill",
};
const JORY: Person = Person {
    id: 8,
    name: "Jory Fenn",
};
pub const AUTHORS: [Person; 2] = [MARA, JORY];

pub const COLLECTIONS: [Collection; 1] = [Collection {
    id: 3,
    title: "Favourites",
    series: &[10],
}];

/// The reader is on book 101's second page (counting from 0), at its fourth paragraph.
pub const PROGRESS: [Progress; 1] = [Progress {
    account: 2,
    book: 101,
    section: 1,
    anchor: Some("//html[1]/BODY/P[4]"),
    updated: "2026-05-01T08:00:00Z",
}];

/// The owner's reading list "Summer", with book 101 of series 10.
#[must_use]
pub fn reading_lists() -> Vec<ReadingList> {
    vec![ReadingList {
        id: 5,
        owner: OWNER.id,
        title: "Summer".into(),
        items: vec![(10, 101)],
    }]
}

/// The three series, built once per call; their books and covers are the same bytes every time.
#[must_use]
pub fn series() -> Vec<Series> {
    vec![
        Series {
            id: 10,
            section: 1,
            name: "The Lantern",
            created: "2026-04-01T00:00:00Z",
            revision: "r1",
            age_rating: 0,
            author: MARA,
            genres: &["Fantasy"],
            summary: "Mara leaves an iron key with Jory by the river.",
            books: vec![
                book(101, "The Lantern", Some(1.0)),
                book(102, "The Iron Key", Some(2.0)),
            ],
            cover: cover(10),
        },
        Series {
            id: 11,
            section: 1,
            name: "Riverside Tales",
            created: "2026-04-02T00:00:00Z",
            revision: "r1",
            age_rating: 12,
            author: JORY,
            genres: &["Mystery"],
            summary: "A ferry, a missing ledger and a town that keeps its secrets.",
            books: vec![book(111, "Riverside Tales", None)],
            cover: cover(11),
        },
        Series {
            id: 12,
            section: 2,
            name: "Old Ledger",
            created: "2026-04-03T00:00:00Z",
            revision: "r1",
            age_rating: 0,
            author: MARA,
            genres: &["History"],
            summary: "Accounts from a harbour office, kept in a careful hand.",
            books: vec![book(121, "Old Ledger", None)],
            cover: cover(12),
        },
    ]
}

/// The series `account` may see: its sections, under its age limit.
#[must_use]
pub fn visible(account: &Account) -> Vec<Series> {
    series()
        .into_iter()
        .filter(|s| {
            account.sections.contains(&s.section) && account.age_limit.is_none_or(|limit| s.age_rating <= limit)
        })
        .collect()
}

/// The account a credential belongs to.
#[must_use]
pub fn account(secret: &str) -> Option<Account> {
    ACCOUNTS.into_iter().find(|a| a.secret == secret)
}

/// A book and its series, by the book's number.
#[must_use]
pub fn book_of(id: i32) -> Option<(Series, Book)> {
    series().into_iter().find_map(|s| {
        let book = s.books.iter().find(|b| b.id == id).cloned()?;
        Some((s, book))
    })
}

fn book(id: i32, title: &'static str, number: Option<f64>) -> Book {
    Book {
        id,
        title,
        number,
        pages: 2,
        words: 30_000,
        isbn: (id % 2 == 1).then(|| format!("97800000{id}0")),
        content: epub(id, title),
        released: "2025-06-01",
    }
}

/// A small valid EPUB with two chapters of synthetic text, the same bytes every run. Each chapter is one page, as
/// Kavita counts an EPUB's pages, with a heading and 500 numbered paragraphs. Its entries are stored rather than
/// compressed, so it is several 32 KiB transfers' worth and a provider has to stream it in parts.
fn epub(id: i32, title: &str) -> Vec<u8> {
    let mut zip = Zip::default();
    zip.entry("mimetype", "application/epub+zip");
    zip.entry(
        "META-INF/container.xml",
        r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
    );
    zip.entry(
        "book.opf",
        &format!(
            r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">contract-{id}</dc:identifier><dc:title>{title}</dc:title><dc:language>en</dc:language></metadata><manifest><item id="one" href="one.xhtml" media-type="application/xhtml+xml"/><item id="two" href="two.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="one"/><itemref idref="two"/></spine></package>"#
        ),
    );
    for (name, heading) in [("one", "Morning"), ("two", "Evening")] {
        let paragraph =
            format!("<p>Synthetic book {id}, {title}. The lantern stays lit until morning.</p>").repeat(500);
        zip.entry(
            &format!("{name}.xhtml"),
            &format!(
                r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{heading}</title></head><body><h1>{heading}</h1>{paragraph}</body></html>"#
            ),
        );
    }
    zip.finish()
}

/// A valid 1×1 PNG with the series' ID in a text chunk, so each cover's bytes differ (Kotlin's bytes exactly).
fn cover(series: i32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    bytes.extend_from_slice(&[
        0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 0xC4, 0x89,
    ]);
    bytes.extend_from_slice(format!("series {series}").as_bytes());
    bytes.extend_from_slice(&[0, 0, 0, 0, 73, 69, 78, 68, 0xAE, 66, 96, 0x82]);
    bytes
}

/// A zip of stored entries, as `ZipOutputStream` writes them with `STORED` and a fixed time.
#[derive(Default)]
struct Zip {
    out: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

/// 2026-01-01 00:00 local time in DOS form (Kotlin sets 1 767 225 600 000 ms; the exact stamp doesn't matter here).
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;

impl Zip {
    fn entry(&mut self, name: &str, content: &str) {
        let data = content.as_bytes();
        let crc = crc32(data);
        let size = u32::try_from(data.len()).unwrap_or(u32::MAX);
        let offset = u32::try_from(self.out.len()).unwrap_or(u32::MAX);
        let name_len = u16::try_from(name.len()).unwrap_or(u16::MAX);
        let common = |b: &mut Vec<u8>| {
            for v in [20u16, 0, 0, DOS_TIME, DOS_DATE] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            for v in [crc, size, size] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.extend_from_slice(&name_len.to_le_bytes());
            b.extend_from_slice(&0u16.to_le_bytes());
        };
        self.out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        common(&mut self.out);
        self.out.extend_from_slice(name.as_bytes());
        self.out.extend_from_slice(data);
        self.central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        self.central.extend_from_slice(&20u16.to_le_bytes());
        common(&mut self.central);
        for v in [0u16, 0, 0] {
            self.central.extend_from_slice(&v.to_le_bytes());
        }
        self.central.extend_from_slice(&0u32.to_le_bytes());
        self.central.extend_from_slice(&offset.to_le_bytes());
        self.central.extend_from_slice(name.as_bytes());
        self.count += 1;
    }

    fn finish(mut self) -> Vec<u8> {
        let at = u32::try_from(self.out.len()).unwrap_or(u32::MAX);
        let length = u32::try_from(self.central.len()).unwrap_or(u32::MAX);
        self.out.append(&mut self.central);
        self.out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        for v in [0u16, 0, self.count, self.count] {
            self.out.extend_from_slice(&v.to_le_bytes());
        }
        self.out.extend_from_slice(&length.to_le_bytes());
        self.out.extend_from_slice(&at.to_le_bytes());
        self.out.extend_from_slice(&0u16.to_le_bytes());
        self.out
    }
}

/// CRC-32 (IEEE), as zip uses it.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail by panicking")]
mod tests {
    use super::*;

    #[test]
    fn ids_are_numbers_or_text() {
        assert_eq!(ContractIds::Numbers.of(10), "10");
        assert_eq!(ContractIds::Text.of(10), "item-α10");
        assert_eq!(ContractIds::Text.parse("item-α10"), Some(10));
        assert_eq!(ContractIds::Text.parse("10"), None);
        assert_eq!(ContractIds::Numbers.parse("010"), None);
    }

    #[test]
    fn a_book_is_a_stored_zip_several_buffers_long() {
        let (_, book) = book_of(102).unwrap();
        assert!(book.content.starts_with(b"PK\x03\x04"));
        assert!(book.content.len() > 2 * 32 * 1024);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            book.content,
            book_of(102).unwrap().1.content,
            "the same bytes every time"
        );
    }

    #[test]
    fn the_restricted_account_sees_no_series_above_its_limit() {
        let ids: Vec<i32> = visible(&RESTRICTED).iter().map(|s| s.id).collect();
        assert_eq!(ids, [10, 12]);
    }
}
