use std::error::Error;

use wordperch_content::parts::{Look, Parts, TAIL};
use wordperch_testkit::library::data::Zip;

const CONTAINER: &str = r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\n a made-up picture";

fn package(cover: &str) -> String {
    format!(
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata/><manifest><item id="one" href="one.xhtml" media-type="application/xhtml+xml"/>{cover}</manifest><spine><itemref idref="one"/></spine></package>"#
    )
}

fn book(cover: &str, pages: usize, filler: usize) -> Vec<u8> {
    let mut zip = Zip::default();
    zip.entry("mimetype", "application/epub+zip");
    zip.entry("META-INF/container.xml", CONTAINER);
    zip.file("before.bin", &vec![7; filler]);
    zip.entry("book.opf", &package(cover));
    zip.file("cover.png", PICTURE);
    zip.file("after.bin", &vec![8; filler]);
    for page in 0..pages {
        zip.entry(&format!("a-page-with-a-rather-long-name-{page}.xhtml"), "<p/>");
    }
    zip.entry(
        "one.xhtml",
        "<html xmlns=\"http://www.w3.org/1999/xhtml\"><body><p>One.</p></body></html>",
    );
    zip.finish()
}

const COVER: &str = r#"<item id="c" href="cover.png" media-type="image/png" properties="cover-image"/>"#;

#[expect(clippy::expect_used, reason = "parts that do not fit together fail the test")]
fn found(file: &[u8]) -> (Look, usize, usize) {
    looked(file).expect("the parts of the file fit together")
}

fn looked(file: &[u8]) -> Result<(Look, usize, usize), Box<dyn Error>> {
    let mut parts = Parts::new(u64::try_from(file.len())?)?;
    let (mut asked, mut bytes) = (0, 0);
    loop {
        let needed = match parts.look() {
            Look::Needs(needed) => needed,
            end @ (Look::Cover(_) | Look::Nothing) => return Ok((end, asked, bytes)),
        };
        let span = usize::try_from(needed.start)?..usize::try_from(needed.end)?;
        let part = file.get(span).ok_or("a part beyond the end was asked for")?;
        parts.put(needed.start, part)?;
        asked += 1;
        bytes += part.len();
        assert!(asked < 10, "the same part is never asked for again");
    }
}

#[test]
fn the_cover_comes_out_of_a_few_small_parts_of_a_big_book() {
    let file = book(COVER, 0, 3_000_000);
    let (look, asked, bytes) = found(&file);
    assert_eq!(look, Look::Cover(PICTURE.to_vec()));
    assert_eq!(
        asked, 3,
        "the end, the container and the package with the picture beside it"
    );
    assert!(bytes < 140_000, "{bytes} of {}", file.len());
}

#[test]
fn a_small_book_is_asked_for_once() {
    let file = book(COVER, 0, 10);
    assert_eq!(found(&file), (Look::Cover(PICTURE.to_vec()), 1, file.len()));
}

#[test]
fn a_long_list_of_files_is_fetched_too() {
    let file = book(COVER, 2000, 200_000);
    let (look, asked, _) = found(&file);
    assert_eq!(look, Look::Cover(PICTURE.to_vec()));
    assert_eq!(asked, 4);
}

#[test]
fn a_file_without_a_cover_or_that_is_no_book_has_nothing() {
    assert_eq!(found(&book("", 0, 300_000)).0, Look::Nothing);
    assert_eq!(found(&vec![0; 500_000]).0, Look::Nothing);
    assert_eq!(found(b"").0, Look::Nothing);
    let mut cut = book(COVER, 0, 300_000);
    cut.truncate(400_000);
    assert_eq!(found(&cut).0, Look::Nothing);
}

#[test]
fn a_picture_that_claims_to_be_huge_is_not_fetched() {
    let mut zip = Zip::default();
    zip.entry("mimetype", "application/epub+zip");
    zip.entry("META-INF/container.xml", CONTAINER);
    zip.entry("book.opf", &package(COVER));
    zip.file("cover.png", &vec![1; 9 << 20]);
    let (look, _, bytes) = found(&zip.finish());
    assert_eq!(look, Look::Nothing);
    assert!(u64::try_from(bytes).unwrap() <= TAIL + (64 << 10), "{bytes}");
}

#[test]
fn a_part_beyond_the_end_is_refused() {
    let mut parts = Parts::new(10).unwrap();
    assert!(parts.put(5, &[0; 6]).is_err());
    assert!(parts.put(u64::MAX, &[0; 6]).is_err());
}
