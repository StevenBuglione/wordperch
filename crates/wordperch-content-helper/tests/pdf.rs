//! pdfium through the real helper. Every fixture PDF's answers are recorded in `tests/fixtures/formats/pdfium/`
//! for the pure checks in `wordperch-content`'s vectors, which build `wp-pdf-text-2` from them; this test fails when
//! pdfium answers differently, which a pdfium upgrade must not do unnoticed. `WORDPERCH_WRITE_PDF_VECTORS=1`
//! rewrites them. The rest checks how the helper fails: a damaged or encrypted file, too many pages, a missing
//! page, a timeout, a crash, the memory limit and a missing pdfium.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;
use wordperch_content::helper::{Helper, HelperError, Job, JobResult, Limits, PDFIUM_ENV, Reply};
use wordperch_content::pdf::{self, PdfError, plan};

fn helper(limits: Limits) -> Helper {
    let helper = Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), limits);
    match std::env::var(PDFIUM_ENV) {
        Ok(library) => helper.env(PDFIUM_ENV, &library),
        Err(_) => helper,
    }
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn pdfs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(pdfs(&path));
        } else if path.extension().is_some_and(|e| e == "pdf") {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// What the helper answers for one PDF: its text, and the words of every chapter (asked for by its first page).
fn answers(path: &Path) -> serde_json::Value {
    let helper = helper(Limits::default());
    let read = helper.run(Job::PdfRead { path: path.to_owned() }).unwrap();
    let mut words = BTreeMap::new();
    if let Reply::Done {
        result: JobResult::Pdf(source),
    } = &read
    {
        for part in plan(&source.outline, source.pages.len()) {
            let page = u32::try_from(part.first).unwrap();
            let reply = helper
                .run(Job::PdfWords {
                    path: path.to_owned(),
                    page,
                })
                .unwrap();
            words.insert(part.first.to_string(), reply);
        }
    }
    json!({ "read": read, "words": words })
}

#[test]
fn the_fixture_pdfs_read_as_recorded() {
    let write = std::env::var("WORDPERCH_WRITE_PDF_VECTORS").is_ok_and(|v| v == "1");
    let out = fixtures().join("formats/pdfium");
    let mut expected = Vec::new();
    for path in pdfs(&fixtures().join("pdf")) {
        let name = path.strip_prefix(fixtures()).unwrap().to_string_lossy().into_owned();
        let file = out.join(format!("{name}.json"));
        let mut value = answers(&path);
        value["input"] = json!(name);
        let text = serde_json::to_string_pretty(&value).unwrap() + "\n";
        if write {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, &text).unwrap();
        } else {
            let committed = fs::read_to_string(&file).unwrap_or_default();
            assert!(
                committed == text,
                "pdfium reads {name} differently from {}; if that is meant, rerun with WORDPERCH_WRITE_PDF_VECTORS=1",
                file.display()
            );
        }
        expected.push(file);
    }
    let stale: Vec<PathBuf> = pdfs_json(&out).into_iter().filter(|f| !expected.contains(f)).collect();
    assert!(stale.is_empty(), "recorded answers for PDFs that are gone: {stale:?}");
}

fn pdfs_json(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for path in entries.map(|e| e.unwrap().path()) {
        if path.is_dir() {
            out.extend(pdfs_json(&path));
        } else {
            out.push(path);
        }
    }
    out
}

fn text_pdf() -> PathBuf {
    fixtures().join("pdf/text.pdf")
}

#[test]
fn pdfium_loads_and_names_itself() {
    match helper(Limits::default()).run(Job::Pdfium).unwrap() {
        Reply::Done {
            result: JobResult::Pdfium { library },
        } => assert!(library.ends_with("libpdfium.so"), "{library}"),
        other => panic!("no pdfium: {other:?}"),
    }
}

#[test]
fn without_pdfium_the_helper_says_so() {
    let helper = Helper::new(env!("CARGO_BIN_EXE_wordperch-content-helper"), Limits::default())
        .env(PDFIUM_ENV, "/nonexistent/libpdfium.so");
    assert_eq!(
        helper.run(Job::Pdfium).unwrap(),
        Reply::Failed {
            code: "pdfium_unavailable".into()
        }
    );
}

fn refusal(result: Result<impl std::fmt::Debug, PdfError>) -> String {
    match result {
        Err(PdfError::Refused(code)) => code,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn what_is_not_a_pdf_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.pdf");
    fs::write(&path, b"%PDF-1.7\nnot really a PDF at all\n").unwrap();
    assert_eq!(refusal(pdf::read(&helper(Limits::default()), &path)), "invalid_pdf");
    let cut = dir.path().join("cut.pdf");
    fs::write(&cut, &fs::read(text_pdf()).unwrap()[..40]).unwrap();
    assert_eq!(refusal(pdf::read(&helper(Limits::default()), &cut)), "invalid_pdf");
}

/// A PDF of `count` empty pages.
fn many_pages(count: usize) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {count} >>",
            (0..count)
                .map(|i| format!("{} 0 R", i + 3))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ];
    objects.extend((0..count).map(|_| "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned()));
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    out
}

#[test]
fn more_than_5000_pages_is_over_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger.pdf");
    fs::write(&path, many_pages(pdf::MAX_PAGES + 1)).unwrap();
    assert_eq!(refusal(pdf::read(&helper(Limits::default()), &path)), "pdf_text_limit");
    // Its pages can still be drawn: the limit is on reading text.
    let out = dir.path().join("page.png");
    let drawn = pdf::render(&helper(Limits::default()), &path, pdf::MAX_PAGES, 480, true, out).unwrap();
    assert_eq!((drawn.width, drawn.height), (480, 480));
}

#[test]
fn a_page_that_is_not_there_is_not_found() {
    let helper = helper(Limits::default());
    assert_eq!(refusal(pdf::read_words(&helper, &text_pdf(), 4)), "page_not_found");
    let out = tempfile::tempdir().unwrap().path().join("page.png");
    assert_eq!(
        refusal(pdf::render(&helper, &text_pdf(), 9, 480, true, out)),
        "page_not_found"
    );
}

#[test]
fn a_helper_past_its_time_is_stopped() {
    let limits = Limits {
        timeout: Duration::from_millis(1),
        ..Limits::default()
    };
    match helper(limits).run(Job::PdfRead { path: text_pdf() }) {
        Err(HelperError::TimedOut(_)) => {}
        other => panic!("expected a timeout, got {other:?}"),
    }
}

#[test]
fn a_page_bigger_than_the_file_limit_is_not_written() {
    let limits = Limits {
        file_bytes: 64,
        ..Limits::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("page.png");
    let error = pdf::render(&helper(limits), &text_pdf(), 0, 2160, true, out.clone()).unwrap_err();
    // Refused when the write fails; killed (SIGXFSZ) when nothing ignores that signal. Never a page.
    eprintln!("stopped: {error}");
    assert_eq!(error.code(), "invalid_pdf");
    assert!(fs::metadata(&out).map_or(true, |m| m.len() <= 64));
}

#[test]
fn a_page_too_big_for_the_memory_limit_crashes_the_helper_not_the_server() {
    // Enough to load pdfium, not to draw a 2160-pixel page: pdfium refuses the bitmap, or the helper aborts
    // when its own copy of the pixels can't be allocated. Either way the server gets an error, not a page.
    for memory_bytes in [72 << 20, 100 << 20] {
        let limits = Limits {
            memory_bytes,
            ..Limits::default()
        };
        let out = tempfile::tempdir().unwrap().path().join("page.png");
        match pdf::render(&helper(limits), &text_pdf(), 0, 2160, true, out) {
            Err(PdfError::Helper(HelperError::Crashed { status, .. })) => {
                eprintln!("{memory_bytes}: crashed, {status}");
            }
            Err(PdfError::Refused(code)) => assert_eq!(code, "invalid_pdf"),
            other => panic!("expected no page, got {other:?}"),
        }
    }
}

#[test]
fn pages_are_drawn_at_the_layout_sizes() {
    let dir = tempfile::tempdir().unwrap();
    let helper = helper(Limits::default());
    let text = dir.path().join("text.png");
    let drawn = pdf::render(&helper, &text_pdf(), 0, 1080, true, text.clone()).unwrap();
    // 612 x 792 points at 1080 / 612: PDFBox's floor of each side.
    assert_eq!((drawn.width, drawn.height), (1080, 1397));
    let bytes = fs::read(&text).unwrap();
    assert_eq!(bytes.len() as u64, drawn.bytes);
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    let rotated = fixtures().join("pdf/corpus/rotated.pdf");
    let turned = dir.path().join("turned.png");
    let drawn = pdf::render(&helper, &rotated, 0, 720, true, turned).unwrap();
    assert_eq!((drawn.width, drawn.height), (720, 556));
    let scan = dir.path().join("scan.jpg");
    let drawn = pdf::render(
        &helper,
        &fixtures().join("pdf/scanned.pdf"),
        1,
        480,
        false,
        scan.clone(),
    )
    .unwrap();
    assert_eq!((drawn.width, drawn.height), (480, 621));
    assert!(fs::read(&scan).unwrap().starts_with(&[0xFF, 0xD8, 0xFF]));
}
