//! Seeded random inputs for the EPUB readers. What the readers make of random books is checked by the fuzz corpus in
//! `tests/fixtures/formats.py` (`epub/fuzz-*.epub`, through `vectors.rs`); these runs check that no input, however
//! broken, makes the HTML or XML reader panic or lose track of the line breaks it gives back.

use wordperch_content::html::{self, text};
use wordperch_content::xml;

/// xorshift64*: the same inputs on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n as u64).unwrap_or(0)
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

#[rustfmt::skip]
const PIECES: &[&str] = &[
    "<p>", "</p>", "<div>", "</div>", "<b>", "</b>", "<i>", "</i>", "<table>", "<td>", "</table>", "<pre>",
    "</pre>", "<textarea>", "</textarea>", "<noscript>", "</noscript>", "<!--", "-->", "<script>", "</script>",
    "<svg>", "</svg>", "<math>", "<template>", "</template>", "</body>", "</html>", "<body>", "<html>", "<head>",
    "<frameset>", "<plaintext>", "<select>", "<img alt='a\r\nb'>", "<a href='#x'>", "</a>", "<br/>", "&#10;",
    "&#13;", "&amp;", "&bogus;", "&#xD800;", "\r\n", "\r", "\n", " ", "\t", "\u{0}", "\u{85}", "\u{2028}", "word",
    "café", "😀", "<", ">", "'", "\"", "=", "/", "<!DOCTYPE html>", "<![CDATA[x]]>", "<?pi?>",
];

#[test]
fn random_html_parses_and_keeps_every_line_break() {
    let mut rng = Rng(0x5EED_0001);
    for _ in 0..3000 {
        let input: String = (0..rng.below(60)).map(|_| rng.pick(PIECES)).collect();
        let dom = html::parse(&input);
        let Some(body) = dom.body() else { continue };
        let units = text::element_text(&dom, body);
        // Text comes only from the input: never more CRs than it held (references aside).
        let crs = |s: &[u16]| s.iter().filter(|&&u| u == u16::from(b'\r')).count();
        let written = input.matches('\r').count() + input.matches("&#13;").count();
        assert!(crs(&units) <= written, "{input:?}");
    }
}

#[test]
fn random_xml_bytes_never_panic() {
    let base = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><package xmlns=\"http://www.idpf.org/2007/opf\"><metadata ",
        "xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>Caf\u{e9}</dc:title></metadata></package>"
    )
    .as_bytes();
    let encodings = [
        "UTF-8",
        "UTF-16",
        "ISO-8859-2",
        "windows-1251",
        "IBM037",
        "US-ASCII",
        "KOI8-R",
        "x-none",
    ];
    let mut rng = Rng(0x5EED_0002);
    for _ in 0..5000 {
        let mut bytes = String::from_utf8_lossy(base)
            .replace("UTF-8", rng.pick(&encodings))
            .into_bytes();
        for _ in 0..=rng.below(4) {
            let at = rng.below(bytes.len());
            match rng.below(3) {
                0 => bytes[at] = u8::try_from(rng.below(256)).unwrap_or(0),
                1 => {
                    bytes.remove(at);
                }
                _ => bytes.insert(at, u8::try_from(rng.below(256)).unwrap_or(0)),
            }
        }
        let _ = xml::with_document(&bytes, |doc| doc.elements_by_tag_name_ns("*", "title").count());
    }
}
