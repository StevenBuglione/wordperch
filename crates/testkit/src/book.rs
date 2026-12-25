use crate::library::Zip;

#[must_use]
pub fn epub(metadata: &str, text: &str) -> Vec<u8> {
    package(metadata, "", text).finish()
}

#[must_use]
pub fn illustrated(metadata: &str, text: &str) -> Vec<u8> {
    let cover = r#"<item id="cover" href="cover.gif" media-type="image/gif" properties="cover-image"/>"#;
    let mut zip = package(metadata, cover, text);
    zip.entry("cover.gif", "GIF89a a lantern");
    zip.finish()
}

#[must_use]
pub fn covered(cover: &[u8]) -> Vec<u8> {
    let item = r#"<item id="cover" href="cover.png" media-type="image/png" properties="cover-image"/>"#;
    let mut zip = package("", item, "A gate stands in the river.");
    zip.file("cover.png", cover);
    zip.finish()
}

fn package(metadata: &str, items: &str, text: &str) -> Zip {
    let mut zip = Zip::default();
    zip.entry("mimetype", "application/epub+zip");
    zip.entry(
        "META-INF/container.xml",
        r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
    );
    zip.entry(
        "book.opf",
        &format!(
            r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">{metadata}</metadata><manifest><item id="one" href="one.xhtml" media-type="application/xhtml+xml"/>{items}</manifest><spine><itemref idref="one"/></spine></package>"#
        ),
    );
    zip.entry(
        "one.xhtml",
        &format!(
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>One</title></head><body><h1>One</h1><p>{text}</p></body></html>"#
        ),
    );
    zip
}

#[must_use]
pub fn protected() -> Vec<u8> {
    let mut zip = Zip::default();
    zip.entry("mimetype", "application/epub+zip");
    zip.entry("META-INF/rights.xml", "<rights/>");
    zip.entry(
        "META-INF/encryption.xml",
        "<encryption xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"/>",
    );
    zip.finish()
}
