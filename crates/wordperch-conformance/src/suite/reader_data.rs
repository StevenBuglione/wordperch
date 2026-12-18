//! A reader's data taken away and put back (M10 S5e): forgetting one book, importing an export's archive, and
//! deleting a WordPerch profile. They run last: forgetting the prepared book takes the first reader's notes, places
//! and conversations about it, and deleting the second reader's profile signs them out everywhere.
//!
//! The first reader exports their data as `wordperch.json`, forgets the book, and imports the export to bring it back;
//! the database comparison then sees every row the import wrote. A second import finds everything already there, and
//! an archive written here puts back what each kind of entry allows: notes found by their words in a file that
//! changed, words that are gone, books the reader can't open, marks, goals and shelves, as JSON and as a ZIP.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused, text};
use crate::client::{As, Payload, Reply};

const IMPORT: &str = "/api/v2/me/import";
const LINK: &str = "/api/v2/me/export-link";
const ELSEWHERE: (&str, &str) = ("Origin", "https://elsewhere.example");

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "forgetting a book takes the reader's data about it",
            run: forget,
        },
        Scenario {
            name: "an import refuses in order",
            run: import_refusals,
        },
        Scenario {
            name: "an import reads odd text and ZIPs as Kotlin does",
            run: import_oddities,
        },
        Scenario {
            name: "an import puts an export back",
            run: import,
        },
        Scenario {
            name: "deleting a profile signs the reader out everywhere",
            run: delete_profile,
        },
    ]
}

/// The first reader's data as `wordperch.json`.
fn exported(cx: &Context<'_>) -> anyhow::Result<Value> {
    let link = cx
        .client
        .post(cx.reader(), LINK, &json!({"format": "json"}))?
        .expect(200)?;
    let path = text(link.json()?, "path")?;
    let reply = cx.client.get(As::Nobody, &format!("/{path}"))?.expect(200)?;
    let archive = reply.json()?.clone();
    ensure!(archive["format"] == "wordperch-reader-archive", "{archive}");
    Ok(archive)
}

fn forget(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    let path = format!("/api/v2/me/books/{}", cx.book);
    let other_site = c.send(Method::DELETE, cx.reader(), &path, None, &[ELSEWHERE])?;
    refused(&other_site, 403, "untrusted_origin")?;
    let long = format!("/api/v2/me/books/{}", "b".repeat(65));
    refused(&c.delete(cx.reader(), &long)?, 404, "book_not_found")?;
    refused(&c.delete(As::Nobody, &path)?, 401, "sign_in_required")?;
    let unknown = "/api/v2/me/books/00000000-0000-0000-0000-000000000000";
    refused(&c.delete(cx.reader(), unknown)?, 404, "book_not_found")?;
    let before = exported(cx)?;
    cx.state.set("reader-data-archive", before.to_string());
    c.delete(cx.reader(), &path)?.expect(204)?;
    // Everything about the book is gone; the rest stays.
    let after = exported(cx)?;
    let notes = after["notes"].as_array().context("no notes")?;
    ensure!(
        notes.iter().all(|n| n["anchor"]["bookId"] != cx.book),
        "a note about the book stayed"
    );
    // Forgetting it again finds nothing to forget.
    c.delete(cx.reader(), &path)?.expect(204)?;
    Ok(())
}

fn post(cx: &Context<'_>, who: As<'_>, media: &str, body: &[u8], headers: &[(&str, &str)]) -> anyhow::Result<Reply> {
    cx.client
        .send_payload(Method::POST, who, IMPORT, Payload::Raw(media, body), headers)
}

fn import_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let archive = br#"{"format":"wordperch-reader-archive","version":1}"#;
    refused(
        &post(cx, cx.reader(), "application/json", archive, &[ELSEWHERE])?,
        403,
        "untrusted_origin",
    )?;
    let oversized = vec![b' '; (32 << 20) + 1];
    refused(
        &post(cx, cx.reader(), "application/json", &oversized, &[])?,
        422,
        "invalid_archive",
    )?;
    refused(
        &post(cx, As::Nobody, "application/json", archive, &[])?,
        401,
        "sign_in_required",
    )?;
    for wrong in [
        json!({"format": "another-archive"}),
        json!({"version": 2}),
        json!({"marks": vec![json!({"bookId": "b", "title": "B", "mark": "next", "at": 1}); 50_001]}),
    ] {
        let bytes = serde_json::to_vec(&wrong)?;
        refused(
            &post(cx, cx.reader(), "application/json", &bytes, &[])?,
            422,
            "invalid_archive",
        )?;
    }
    for odd in [&b"not json"[..], b"PK\x03\x04 a broken zip", &[0xff, 0xfe, b'{', b'}']] {
        refused(
            &post(cx, cx.reader(), "application/octet-stream", odd, &[])?,
            422,
            "invalid_archive",
        )?;
    }
    let without = zip(&[("WordPerch/notes.md", b"# Notes".as_slice(), false)]);
    refused(
        &post(cx, cx.reader(), "application/zip", &without, &[])?,
        422,
        "invalid_archive",
    )?;
    Ok(())
}

/// Text kotlinx reads its own way with `ignoreUnknownKeys`, and ZIPs the JDK's `ZipInputStream` throws on (Kotlin's
/// 500 carries the exception's message, or nothing). Nothing here writes: each archive read is empty.
fn import_oddities(cx: &Context<'_>) -> anyhow::Result<()> {
    let texts: [(&[u8], u16); 11] = [
        (br#"{"version":"1"}"#, 200),
        (br#"{"x":{a b c}, "y":[1 2 :]}"#, 200),
        (br#"{"x":hello}"#, 200),
        (br#"{"version":01}"#, 200),
        (br#"{"x":1,"x":{"y"}}"#, 200),
        (b"\xef\xbb\xbf{}", 422),
        (br#"{"notes":[],"notes":[1]}"#, 422),
        (br#"{"version":1,}"#, 422),
        (br#"{"x":}"#, 422),
        (br#"{"x":{]}"#, 422),
        (b"", 422),
    ];
    for (body, status) in texts {
        post(cx, cx.reader(), "application/octet-stream", body, &[])?.expect(status)?;
    }
    let json = br#"{"format":"wordperch-reader-archive","version":1}"#;
    let (stored, deflated) = (Local::stored(json), Local::deflated(json));
    let zips = [
        (Local { crc: Some(1), ..stored }.zip(b"wordperch.json"), 500),
        (
            [Local::stored(b"hi").zip(b"a\xc3("), stored.zip(b"wordperch.json")].concat(),
            500,
        ),
        (Local { flags: 1, ..stored }.zip(b"wordperch.json"), 500),
        (Local { flags: 8, ..stored }.zip(b"wordperch.json"), 500),
        (Local { method: 99, ..stored }.zip(b"wordperch.json"), 500),
        (
            Local {
                size: Some(3),
                ..deflated
            }
            .zip(b"wordperch.json"),
            500,
        ),
        (Local { flags: 8, ..deflated }.zip(b"wordperch.json"), 500),
        (deflated.zip(b"wordperch.json")[..50].to_vec(), 500),
        (stored.zip(b"wordperch.json")[..35].to_vec(), 500),
        (
            [&b"PK\x03\x04\x14\0\0\0\x08\0"[..], &[0; 16], b"\x01\0\0\0a\xff\xff"].concat(),
            500,
        ),
        (Local::stored(b"").zip(b"wordperch.json"), 422),
        (
            [
                Local {
                    crc: Some(5),
                    ..Local::stored(b"")
                }
                .zip(b"x"),
                deflated.zip(b"d/wordperch.json"),
            ]
            .concat(),
            200,
        ),
    ];
    for (zip, status) in zips {
        if status == 500 {
            // Kotlin's uncaught exception: a 500 the contract doesn't declare, compared but not judged by it.
            cx.client
                .thrown(Method::POST, cx.reader(), IMPORT, Payload::Raw("application/zip", &zip))?
                .expect(status)?;
        } else {
            post(cx, cx.reader(), "application/zip", &zip, &[])?.expect(status)?;
        }
    }
    Ok(())
}

/// A ZIP's local header and data, written as asked, odd or not: an unsigned data descriptor follows the data when
/// the flags say so.
#[derive(Clone, Copy)]
struct Local<'a> {
    data: &'a [u8],
    method: u16,
    flags: u16,
    crc: Option<u32>,
    size: Option<u32>,
}

impl<'a> Local<'a> {
    const fn stored(data: &'a [u8]) -> Self {
        Self {
            data,
            method: 0,
            flags: 0,
            crc: None,
            size: None,
        }
    }

    const fn deflated(data: &'a [u8]) -> Self {
        Self {
            method: 8,
            ..Self::stored(data)
        }
    }

    fn zip(self, name: &[u8]) -> Vec<u8> {
        let packed = if self.method == 8 {
            miniz_oxide::deflate::compress_to_vec(self.data, 6)
        } else {
            self.data.to_vec()
        };
        let crc = self.crc.unwrap_or_else(|| crc32(self.data));
        let size = self.size.unwrap_or(u32::try_from(self.data.len()).unwrap_or(u32::MAX));
        let fields = [crc, u32::try_from(packed.len()).unwrap_or(u32::MAX), size];
        let mut out = b"PK\x03\x04\x14\0".to_vec();
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&self.method.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        for value in fields {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(name);
        out.extend_from_slice(&packed);
        if self.flags & 8 != 0 {
            for value in fields {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out
    }
}

fn report(reply: Reply) -> anyhow::Result<Value> {
    Ok(reply.expect(200)?.json()?.clone())
}

fn import(cx: &Context<'_>) -> anyhow::Result<()> {
    let archive = cx
        .state
        .get("reader-data-archive")
        .context("the forget scenario exported nothing")?;
    let back = report(post(cx, cx.reader(), "application/json", archive.as_bytes(), &[])?)?;
    ensure!(back["alreadyHere"].is_number(), "{back}");
    let again = report(post(cx, cx.reader(), "application/json", archive.as_bytes(), &[])?)?;
    ensure!(again["notes"] == 0 && again["bookmarks"] == 0, "{again}");
    let written = serde_json::to_vec(&written(cx, &serde_json::from_str(&archive)?)?)?;
    report(post(cx, cx.reader(), "application/json", &written, &[])?)?;
    // The same archive in an export's ZIP, beside other files: stored, then compressed. All of it is here already.
    for compressed in [false, true] {
        let entries = [
            ("WordPerch/README.txt", b"An export".as_slice(), compressed),
            ("WordPerch/wordperch.json", written.as_slice(), compressed),
            ("other/wordperch.json", b"{}".as_slice(), false),
        ];
        let reply = report(post(cx, cx.reader(), "application/zip", &zip(&entries), &[])?)?;
        ensure!(reply["notes"] == 0, "{reply}");
    }
    Ok(())
}

/// An archive written here for the prepared book: entries of every kind, some refused, some placed by their words.
fn written(cx: &Context<'_>, export: &Value) -> anyhow::Result<Value> {
    let (_, href) = cx.chapter()?;
    let sha = export["notes"][0]["anchor"]["editionSha256"]
        .as_str()
        .or_else(|| export["places"][0]["anchor"]["editionSha256"].as_str())
        .unwrap_or_default()
        .to_owned();
    let changed = "f".repeat(64);
    let anchor = |sha: &str, start: i32, end: i32| json!({"bookId": cx.book, "title": "The Lantern", "editionSha256": sha, "href": href, "start": start, "end": end});
    let missing = json!({"bookId": "5ef05e00-missing-book", "title": "A Missing Book", "editionSha256": changed,
                         "href": "x.xhtml", "start": 0, "end": 4});
    let note = |id: &str, anchor: Value, quote: &str| {
        json!({"id": id, "anchor": anchor, "quote": quote, "body": "Kept from elsewhere.", "tags": ["kept"],
               "createdAt": 1_700_000_000, "updatedAt": 1_700_000_100, "unknown": true})
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    Ok(json!({
        "format": "wordperch-reader-archive", "version": 1, "exportedAt": 1, "later": {"field": 1},
        "notes": [
            note("5ef05e00-0000-4000-8000-000000000101", anchor(&changed, 900, 924), "Jory watched Mara leave."),
            note("5ef05e00-0000-4000-8000-000000000102", anchor(&changed, 0, 10), "Words that are nowhere in the book"),
            note("5ef05e00-0000-4000-8000-000000000103", anchor(&changed, 4, 11), "lantern"),
            note("5ef05e00-0000-4000-8000-000000000104", anchor(&sha, 0, 12), "The lantern by the quay…"),
            note("5ef05e00-0000-4000-8000-000000000105", anchor(&sha, 0, 1 << 30), "Past the end"),
            note("5ef05e00-0000-4000-8000-000000000106", missing.clone(), "Somewhere else."),
        ],
        "bookmarks": [
            {"anchor": anchor(&changed, 3, 3), "excerpt": "Mara called to Jory.", "chapter": 1, "createdAt": 1_700_000_200},
            {"anchor": anchor(&changed, 3, 3), "excerpt": "Gone from every page.", "createdAt": 1_700_000_200},
            {"anchor": anchor(&sha, 40, 40), "excerpt": "glowed", "createdAt": 4_000_000_000_u64},
            {"anchor": missing, "excerpt": "x", "createdAt": 1},
        ],
        "places": [{"anchor": anchor(&sha, 20, 20)}],
        "marks": [
            {"bookId": cx.book, "title": "The Lantern", "mark": "next", "at": 1_700_000_300},
            {"bookId": cx.book, "title": "The Lantern", "mark": "someday", "at": 1},
            {"bookId": "5ef05e00-missing-book", "title": "A Missing Book", "mark": "hidden", "at": 1},
        ],
        "ratings": [{"bookId": cx.book, "title": "The Lantern", "rating": "loved", "at": 1_700_000_400}],
        "chapters": [
            {"bookId": cx.book, "title": "The Lantern", "editionSha256": changed, "href": href,
             "completedAt": 1_700_000_500, "mode": "focus"},
            {"bookId": cx.book, "title": "The Lantern", "editionSha256": changed, "href": "nowhere.xhtml",
             "completedAt": 1, "mode": "page"},
            {"bookId": cx.book, "title": "The Lantern", "editionSha256": changed, "href": href,
             "completedAt": 1, "mode": "skimmed"},
        ],
        "readingTime": [
            {"bookId": cx.book, "title": "The Lantern", "hour": now / 3600 - 30, "millis": 120_000, "words": 300},
            {"bookId": cx.book, "title": "The Lantern", "hour": now / 3600 + 30, "millis": 1, "words": 1},
            {"bookId": "5ef05e00-other-book", "title": "Another Book", "hour": 1, "millis": 1, "words": 1},
        ],
        "finishes": [
            {"bookId": cx.book, "title": "The Lantern", "at": now - 86_400, "source": "elsewhere"},
            {"bookId": cx.book, "title": "The Lantern", "at": 1, "source": "mark"},
        ],
        "goals": {"booksPerYear": 24, "minutesPerDay": 30},
        "shelves": [
            {"kind": "collection", "name": "Imported favourites", "description": "From the archive",
             "books": [cx.book, cx.book, "", "x".repeat(201), "5ef05e00-later-book"]},
            {"kind": "smart", "name": "Imported epubs", "rules": {"formats": ["epub"], "later": 1}, "sort": "title"},
            {"kind": "collection", "name": "  imported FAVOURITES "},
            {"kind": "collection", "name": ""},
        ],
    }))
}

fn delete_profile(cx: &Context<'_>) -> anyhow::Result<()> {
    let Some(other) = cx.state.get("other") else {
        return Ok(());
    };
    let c = cx.client;
    let other = As::Cookie(&other);
    refused(
        &c.send(Method::DELETE, other, "/api/v2/me", None, &[ELSEWHERE])?,
        403,
        "untrusted_origin",
    )?;
    refused(&c.delete(As::Nobody, "/api/v2/me")?, 401, "sign_in_required")?;
    let gone = c.delete(other, "/api/v2/me")?.expect(204)?;
    ensure!(
        gone.header_values("set-cookie")
            .iter()
            .any(|v| v.starts_with("wordperch-reader=;")),
        "the reader's cookie wasn't cleared"
    );
    refused(&c.get(other, "/api/v2/me")?, 401, "sign_in_required")?;
    refused(&c.delete(other, "/api/v2/me")?, 401, "sign_in_required")?;
    Ok(())
}

/// A ZIP of `entries` (name, bytes, compressed), as an export writes it: local headers, then the central directory.
fn zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data, compressed) in entries {
        let packed = if *compressed {
            miniz_oxide::deflate::compress_to_vec(data, 6)
        } else {
            data.to_vec()
        };
        let offset = u32::try_from(out.len()).unwrap_or(u32::MAX);
        let mut fields = Vec::new();
        fields.extend_from_slice(&20_u16.to_le_bytes());
        fields.extend_from_slice(&0_u16.to_le_bytes());
        fields.extend_from_slice(&(if *compressed { 8_u16 } else { 0 }).to_le_bytes());
        fields.extend_from_slice(&[0, 0, 0x21, 0]);
        fields.extend_from_slice(&crc32(data).to_le_bytes());
        fields.extend_from_slice(&u32::try_from(packed.len()).unwrap_or(u32::MAX).to_le_bytes());
        fields.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_le_bytes());
        fields.extend_from_slice(&u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
        fields.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&fields);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&packed);
        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20_u16.to_le_bytes());
        central.extend_from_slice(&fields);
        central.extend_from_slice(&[0; 10]);
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let (at, size) = (out.len(), central.len());
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    let count = u16::try_from(entries.len()).unwrap_or(u16::MAX).to_le_bytes();
    out.extend_from_slice(&count);
    out.extend_from_slice(&count);
    out.extend_from_slice(&u32::try_from(size).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(&u32::try_from(at).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

/// CRC-32 as ZIP keeps it.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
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
