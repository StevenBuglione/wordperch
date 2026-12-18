//! `wp-pdf-text-2` (#266), built from pdfium's recorded answers (`formats/pdfium/`, written by the helper's tests),
//! against the recorded `wp-pdf-text-1` vectors (`formats/books/pdf/`). The text itself may differ; the chapter plan,
//! the pages, the scan rule, the metadata, the markup and the failures may not. The `-2` vectors are recorded in
//! `formats/pdf-2/` (`WORDPERCH_WRITE_PDF_VECTORS=1` rewrites them), with how many of a reader's notes, places and
//! ranges on the `-1` text the edition map carries to the right place in the `-2` text, which must stay at or above
//! [`GATE`].

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use wordperch_content::blocks::reading_blocks;
use wordperch_content::helper::{JobResult, Reply};
use wordperch_content::pdf::{self, PdfBook, PdfSource};
use wordperch_domain::reading::edition_map::{Texts, locate, place, range};

use super::{SplitMix, fixture, root, sha256_hex, str_of};

/// The least share of notes, places and ranges that must carry to the right place, over all the PDFs; and for each
/// PDF whose `-1` and `-2` words are the same, all of them.
const GATE: f64 = 0.98;

fn recordings() -> Vec<(String, Value)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    walk(&root().join("pdfium"), &mut paths);
    paths.sort();
    assert!(paths.len() >= 10, "expected pdfium's answers for every fixture PDF");
    paths
        .iter()
        .map(|path| {
            let value: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            (str_of(&value["input"]).to_owned(), value)
        })
        .collect()
}

fn source(reply: &Value) -> Result<PdfSource, String> {
    match serde_json::from_value::<Reply>(reply.clone()).unwrap() {
        Reply::Done {
            result: JobResult::Pdf(source),
        } => Ok(source),
        Reply::Done { result } => panic!("not a PDF: {result:?}"),
        Reply::Failed { code } => Err(code),
    }
}

fn book(recording: &Value) -> Result<PdfBook, String> {
    pdf::build(&source(&recording["read"])?).map_err(|e| e.code().to_owned())
}

/// The words of every page, as the recorded vector keys them (from 1).
fn words(recording: &Value, book: &PdfBook) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if !book.layout.text {
        return out;
    }
    for (first, reply) in recording["words"].as_object().unwrap() {
        let source = source(reply).unwrap();
        let first: usize = first.parse().unwrap();
        for (page, words) in pdf::words(&source, first).unwrap() {
            out.insert((page + 1).to_string(), words.to_json());
        }
    }
    out
}

/// What preparing the PDF stores and serves, in the shape of a recorded book vector.
fn vector(input: &str, recording: &Value) -> Value {
    let book = match book(recording) {
        Ok(book) => book,
        Err(code) => return json!({ "input": input, "textVersion": pdf::TEXT_VERSION, "error": code }),
    };
    let resources: Vec<Value> = book
        .resources
        .iter()
        .map(|r| {
            json!({ "href": r.href, "text": r.text, "utf16Length": r.text.encode_utf16().count(),
                "textSha256": sha256_hex(r.text.as_bytes()) })
        })
        .collect();
    let blocks: Vec<Value> = reading_blocks(book.resources.iter().map(|r| (r.href.as_str(), r.text.as_str())))
        .into_iter()
        .map(|b| {
            json!({"id": b.id, "href": b.href, "spineIndex": b.spine_index, "start": b.start, "end": b.end,
                "sha256": b.sha256})
        })
        .collect();
    let hrefs = book.resources.iter().map(|r| r.href.as_str()).chain(["missing.xhtml"]);
    let markup: serde_json::Map<String, Value> = hrefs.map(|h| (h.to_owned(), json!(book.markup_json(h)))).collect();
    let mut vector = json!({
        "input": input,
        "textVersion": pdf::TEXT_VERSION,
        "resources": resources,
        "blocks": blocks,
        "metadata": book.metadata.to_json(),
        "markup": markup,
        "layout": book.layout.to_json(),
    });
    // A scan has no words, as in the recorded vectors.
    if book.layout.text {
        vector["words"] = json!(words(recording, &book));
    }
    vector
}

fn recorded(input: &str) -> Value {
    fixture(&format!("books/{input}.json"))
}

fn texts(vector: &Value) -> Vec<(String, String)> {
    vector["resources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| (str_of(&r["href"]).to_owned(), str_of(&r["text"]).to_owned()))
        .collect()
}

/// The layout's pages without their offsets: what the reader lays out, which `-2` must keep.
fn pages(vector: &Value) -> Option<Value> {
    let layout: Value = serde_json::from_str(vector["layout"].as_str()?).unwrap();
    let mut layout = layout;
    for page in layout["pages"].as_array_mut().unwrap() {
        page.as_object_mut().unwrap().remove("offset");
    }
    Some(layout)
}

#[test]
fn pdf_text_2_keeps_the_recorded_plan_pages_metadata_and_failures() {
    for (input, recording) in recordings() {
        let ours = vector(&input, &recording);
        let theirs = recorded(&input);
        assert_eq!(ours["error"], theirs["error"], "{input}: refused differently");
        if theirs.get("error").is_some() {
            continue;
        }
        let hrefs = |v: &Value| texts(v).into_iter().map(|(h, _)| h).collect::<Vec<_>>();
        assert_eq!(hrefs(&ours), hrefs(&theirs), "{input}: chapters");
        assert_eq!(pages(&ours), pages(&theirs), "{input}: pages");
        assert_eq!(ours["metadata"], theirs["metadata"], "{input}: metadata");
        assert_eq!(ours["markup"], theirs["markup"], "{input}: markup");
        let keys = |v: &Value| v["words"].as_object().map(|w| w.keys().cloned().collect::<Vec<_>>());
        assert_eq!(keys(&ours), keys(&theirs), "{input}: pages with words");
    }
}

/// A chapter's words (runs between whitespace) with their UTF-16 starts and ends.
fn tokens(text: &str) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    let mut current: Option<(String, usize)> = None;
    for c in text.chars() {
        if wordperch_domain::utf16::is_whitespace(c) {
            if let Some((word, start)) = current.take() {
                out.push((word, start, at));
            }
        } else {
            current.get_or_insert_with(|| (String::new(), at)).0.push(c);
        }
        at += c.len_utf16();
    }
    if let Some((word, start)) = current {
        out.push((word, start, at));
    }
    out
}

/// Each `-1` word's `-2` word, where the longest common subsequence of the two chapters' words pairs them.
fn align(old: &[(String, usize, usize)], new: &[(String, usize, usize)]) -> Vec<Option<usize>> {
    let (n, m) = (old.len(), new.len());
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if old[i].0 == new[j].0 {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let mut pairs = vec![None; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old[i].0 == new[j].0 {
            pairs[i] = Some(j);
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

/// How many of each kind carried to the right place, of how many.
#[derive(Debug, Default, Clone, Copy)]
struct Tally {
    notes: (u32, u32),
    places: (u32, u32),
    ranges: (u32, u32),
}

impl Tally {
    fn add(&mut self, other: Tally) {
        for (a, b) in [
            (&mut self.notes, other.notes),
            (&mut self.places, other.places),
            (&mut self.ranges, other.ranges),
        ] {
            a.0 += b.0;
            a.1 += b.1;
        }
    }

    fn json(&self) -> Value {
        let rate = |(carried, total): (u32, u32)| json!({ "carried": carried, "total": total });
        json!({ "notes": rate(self.notes), "places": rate(self.places), "ranges": rate(self.ranges) })
    }

    fn lowest(&self) -> f64 {
        [self.notes, self.places, self.ranges]
            .iter()
            .map(|&(c, t)| if t == 0 { 1.0 } else { f64::from(c) / f64::from(t) })
            .fold(1.0, f64::min)
    }
}

fn units(at: usize) -> i32 {
    i32::try_from(at).unwrap()
}

/// A reader's notes (a quote of 1 to 12 words from every word), places (every word's start) and ranges (the notes'
/// spans) on chapter `href` of the `-1` text, carried to the `-2` texts as `NoteCarryOver` carries them: right when
/// they land on the words the `-1` words pair with.
fn carry(href: &str, old: &str, new: &str, texts: &Texts, random: &mut SplitMix) -> Tally {
    let (from, to) = (tokens(old), tokens(new));
    let pairs = align(&from, &to);
    let units_of = |text: &str, a: usize, b: usize| {
        let all: Vec<u16> = text.encode_utf16().collect();
        String::from_utf16(&all[a..b]).unwrap()
    };
    let mut tally = Tally::default();
    for (i, &(_, start, _)) in from.iter().enumerate() {
        let last = (i + random.below(12)).min(from.len() - 1);
        let end = from[last].2;
        let want_start = pairs[i].map(|j| to[j].1);
        let want_end = pairs[last].map(|j| to[j].2);
        let quote = units_of(old, start, end);
        let note = locate(texts, href, units(start), &quote);
        tally.notes.1 += 1;
        tally.notes.0 += u32::from(note == want_start.map(|s| (href.to_owned(), units(s))));
        let spot = place(old, texts, href, units(start));
        tally.places.1 += 1;
        tally.places.0 += u32::from(spot == want_start.map(|s| (href.to_owned(), units(s))));
        let span = range(old, texts, href, units(start), units(end));
        let want = want_start
            .zip(want_end)
            .map(|(s, e)| (href.to_owned(), units(s), units(e)));
        tally.ranges.1 += 1;
        tally.ranges.0 += u32::from(span.is_some() && span == want);
    }
    tally
}

fn carry_over(input: &str, ours: &Value, theirs: &Value) -> Tally {
    let new = texts(ours);
    let index = Texts::new(new.iter().map(|(h, t)| (h.as_str(), t.as_str())));
    let mut random = SplitMix(266);
    let mut tally = Tally::default();
    for (href, old) in texts(theirs) {
        let text = new.iter().find(|(h, _)| *h == href).map_or("", |(_, t)| t.as_str());
        if old.is_empty() {
            continue;
        }
        tally.add(carry(&href, &old, text, &index, &mut random));
    }
    eprintln!("{input}: {}", tally.json());
    tally
}

#[test]
fn pdf_text_2_is_recorded_and_carries_the_notes_and_places_of_text_1() {
    let write = std::env::var("WORDPERCH_WRITE_PDF_VECTORS").is_ok_and(|v| v == "1");
    let mut total = Tally::default();
    for (input, recording) in recordings() {
        let mut ours = vector(&input, &recording);
        let theirs = recorded(&input);
        if ours.get("error").is_none() {
            let tally = carry_over(&input, &ours, &theirs);
            let same_words = texts(&ours)
                .iter()
                .zip(texts(&theirs))
                .all(|((_, a), (_, b))| tokens(a).iter().map(|t| &t.0).eq(tokens(&b).iter().map(|t| &t.0)));
            if same_words {
                assert!(
                    tally.lowest() >= 1.0,
                    "{input}: the same words, but not every note carried: {tally:?}"
                );
            }
            total.add(tally);
            ours["carryOver"] = tally.json();
        }
        let file = root().join("pdf-2").join(format!("{input}.json"));
        let text = serde_json::to_string_pretty(&ours).unwrap() + "\n";
        if write {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, text).unwrap();
        } else {
            let committed = fs::read_to_string(&file).unwrap_or_default();
            assert!(
                committed == text,
                "{input}: wp-pdf-text-2 changed; WORDPERCH_WRITE_PDF_VECTORS=1 rewrites {file:?}"
            );
        }
    }
    eprintln!("all: {}", total.json());
    assert!(total.lowest() >= GATE, "carry-over below {GATE}: {}", total.json());
}
