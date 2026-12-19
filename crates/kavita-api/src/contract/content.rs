use std::path::Path;

use super::upstream::{Reply, Upstream};
use super::{KEY, client, failed, held, keyed};
use crate::Failure;
use crate::client::Client;
use crate::cover::{COVER_TYPES, Cover, MAX_COVER};
use crate::download::{MAX_ORIGINAL_BYTES, Receipt};

const BOOK_SHA256: &str = "e0a942f0fa09aaf27d14cb9757568f5012c84e7c335400fbd11fe2664e37c8c0";

fn book() -> Vec<u8> {
    b"PK\x03\x04 a synthetic book\n".repeat(2048)
}

fn image(kind: &'static str, bytes: Vec<u8>) -> Reply {
    Reply::bytes(kind, bytes)
}

async fn cover<K: Client>(reply: Reply, chapter: Option<&str>) -> Result<Result<Cover, Failure>, String> {
    let upstream = Upstream::start(&[("Image/series-cover", reply.clone()), ("Image/chapter-cover", reply)])?;
    Ok(client::<K>(&upstream)?.cover(KEY, "42", chapter).await)
}

pub async fn a_cover_is_a_bounded_image<K: Client>() -> Result<(), String> {
    let png = vec![0x89, 0x50, 0x4e, 0x47, 1];
    let upstream = Upstream::start(&[
        ("Image/series-cover", image("image/png", png.clone())),
        ("Image/chapter-cover", image("image/webp; charset=binary", vec![2; 8])),
    ])?;
    let kavita: K = client(&upstream)?;
    let series = held("a series cover", kavita.cover(KEY, "42", None).await)?;
    let expected = Cover {
        content_type: "image/png",
        bytes: png,
    };
    assert_eq!(series, expected);
    let chapter = held("a chapter cover", kavita.cover(KEY, "42", Some("101")).await)?;
    assert_eq!((chapter.content_type, chapter.bytes.len()), ("image/webp", 8));
    keyed(&upstream);
    let targets: Vec<String> = upstream.seen().into_iter().map(|r| r.target).collect();
    assert_eq!(
        targets,
        [
            "/api/Image/series-cover?seriesId=42",
            "/api/Image/chapter-cover?chapterId=101"
        ]
    );
    for kind in COVER_TYPES {
        let got = held(kind, cover::<K>(image(kind, vec![3; 4]), None).await?)?;
        assert_eq!(got.content_type, kind);
    }
    let largest = held(
        "the largest cover",
        cover::<K>(image("image/jpeg", vec![4; MAX_COVER]), None).await?,
    )?;
    assert_eq!(largest.bytes.len(), MAX_COVER);
    for (step, reply) in [
        ("a cover past the limit", image("image/jpeg", vec![4; MAX_COVER + 1])),
        (
            "a page that is not an image",
            image("text/html", b"<html></html>".to_vec()),
        ),
        (
            "an image of an unknown kind",
            image("image/svg+xml", b"<svg/>".to_vec()),
        ),
        ("a cover without a kind", Reply::bytes("", vec![5; 4])),
        ("an empty cover", image("image/png", Vec::new())),
        ("a cover the reader may not see", Reply::status(403)),
        ("a missing cover", Reply::status(404)),
    ] {
        failed(step, cover::<K>(reply, None).await?, "upstream_not_found")?;
    }
    failed(
        "a rejected key",
        cover::<K>(Reply::status(401), None).await?,
        "upstream_key_rejected",
    )?;
    failed(
        "a failing Kavita",
        cover::<K>(Reply::status(500), None).await?,
        "upstream_unavailable",
    )?;
    let asked = upstream.seen().len();
    failed(
        "a series Kavita cannot have",
        kavita.cover(KEY, "x", None).await,
        "upstream_not_found",
    )?;
    failed(
        "a chapter Kavita cannot have",
        kavita.cover(KEY, "42", Some("0")).await,
        "upstream_not_found",
    )?;
    assert_eq!(upstream.seen().len(), asked, "an impossible id is never asked for");
    Ok(())
}

async fn download<K: Client>(reply: Reply, path: &Path, limit: u64) -> Result<Result<Receipt, Failure>, String> {
    let upstream = Upstream::start(&[("Download/chapter", reply)])?;
    Ok(client::<K>(&upstream)?.download(KEY, "101", path, limit).await)
}

pub async fn a_download_writes_the_exact_bytes_within_its_limit<K: Client>(folder: &Path) -> Result<(), String> {
    let book = book();
    let size = held("the book's size", u64::try_from(book.len()))?;
    let declared = held("the declared size", i64::try_from(book.len()))?;
    let expected = Receipt {
        bytes: size,
        sha256: BOOK_SHA256.to_owned(),
        declared_bytes: Some(declared),
    };
    let upstream = Upstream::start(&[("Download/chapter", Reply::bytes("application/epub+zip", book.clone()))])?;
    let kavita: K = client(&upstream)?;
    let path = folder.join("book.part");
    let receipt = held("download", kavita.download(KEY, "101", &path, MAX_ORIGINAL_BYTES).await)?;
    assert_eq!(receipt, expected);
    assert!(
        held("the written book", std::fs::read(&path))? == book,
        "the file holds the exact bytes"
    );
    let mut sink = Vec::new();
    let streamed = held("stream", kavita.stream(KEY, "101", size, &mut sink).await)?;
    assert_eq!(streamed, expected);
    assert!(sink == book, "the sink holds the exact bytes");
    keyed(&upstream);
    let targets: Vec<String> = upstream.seen().into_iter().map(|r| r.target).collect();
    assert_eq!(targets, ["/api/Download/chapter?chapterId=101"; 2]);

    let over = kavita.download(KEY, "101", &folder.join("over.part"), size - 1).await;
    failed("a book past the limit", over, "epub_size_limit")?;
    let mut sink = Vec::new();
    failed(
        "a book past the limit",
        kavita.stream(KEY, "101", 16, &mut sink).await,
        "epub_size_limit",
    )?;
    let path = folder.join("other.part");
    let empty = Reply::bytes("application/epub+zip", Vec::new());
    failed(
        "an empty book",
        download::<K>(empty, &path, 100).await?,
        "incomplete_epub",
    )?;
    for (status, code) in [
        (401, "download_denied"),
        (403, "download_denied"),
        (404, "book_not_found"),
        (500, "upstream_unavailable"),
        (302, "upstream_unavailable"),
    ] {
        failed(
            &format!("a {status} download"),
            download::<K>(Reply::status(status), &path, 100).await?,
            code,
        )?;
    }
    let asked = upstream.seen().len();
    let impossible = kavita.download(KEY, "x", &path, 100).await;
    failed("a chapter Kavita cannot have", impossible, "upstream_not_found")?;
    assert_eq!(upstream.seen().len(), asked, "an impossible id is never asked for");
    Ok(())
}
