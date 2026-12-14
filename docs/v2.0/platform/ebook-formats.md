# Reading KEPUB and FB2, and Kindle books

**Implementation record · December 14, 2026 · [#126](https://github.com/StevenBuglione/wordperch/issues/126).** WordPerch reads KEPUB and FictionBook 2 (FB2) books by converting each, once, on the server, to the EPUB the reader already uses. The original is kept as it came for **Download original**. Kindle books (MOBI, AZW3) are refused with a clear message for now; [the findings below](#mobi-and-azw3) explain why. The code is `services/server/src/main/kotlin/wordperch/server/content/Ebooks.kt`.

## Server ingestion

| Step | Behaviour |
| --- | --- |
| Format | Preparing a book reads its first bytes, after the PDF and comic checks. An EPUB whose first chapters hold Kobo's `koboSpan` spans is a KEPUB. An XML file whose root is `FictionBook` is an FB2, and so is a zip that holds only one `.fb2` file. A Palm database of type `BOOKMOBI` is a Kindle book. Anything else must be an EPUB, as before. |
| KEPUB | Each XHTML file has its `koboSpan` spans and the `book-columns` and `book-inner` divs taken out, keeping what they hold. Tags are matched by depth, so a closing tag goes only with its own opening tag. Comments and every other byte are left as they were, and so is every other file in the book. The reading text is therefore exactly that of the same book's plain EPUB, so places, notes and highlights mean the same in both. The text version is `wp-kepub-1`. |
| FB2 | An EPUB 3 is written from the FB2's own elements. Each top-level section of the main body is a chapter, or each section inside a single section that holds them all. The body's title and epigraphs open the first chapter. Section titles are headings, one level deeper for each nested section. Emphasis, strong, strikethrough, sub/superscript, code, epigraphs with their authors, quotations, poems (a paragraph per verse) and subtitles keep their meaning. A table reads a row at a time, its cells separated by " · ". Pictures come from the file's binaries (JPEG, PNG, GIF), inline or as figures, and the cover picture is the EPUB's cover image. The notes body becomes a notes chapter, and each note link becomes a note reference that carries its note's words. Title, authors, language and publisher come from the description. The XML's declared encoding is read, so windows-1251 books keep their Cyrillic. The XML is parsed with document types and outside entities refused. The text version is `wp-fb2-1`. |
| Converted copy | The EPUB is kept under `staging/converted/<digest>.epub`, beside the originals. It is a cache: never backed up, deleted when its original is evicted, and made again from the original when it's missing (after a restore, for example). Every entry carries the same date and order, so converting the same original again gives the same bytes and the same reading text, and anchors stay put across re-imports. A book opened again within the hour reuses its prepared copy, as an EPUB does ([#77](https://github.com/StevenBuglione/wordperch/issues/77)), and keeps its own text version. |
| Catalog | Books whose files are `.kepub` or `.fb2` (as well as `.epub` and `.zip`, which covers `.kepub.epub` and `.fb2.zip`) count as readable. Kindle files don't. |
| Download original | The file as it came, with its own name and type: `.kepub.epub` (`application/epub+zip`), `.fb2` (`application/x-fictionbook+xml`) or `.fb2.zip`. |
| Size | KEPUB and FB2 originals have the EPUB limit of 32 MiB. An FB2's pictures may total 32 MiB, each up to 8 MiB; larger pictures are left out. |

### Refusals

| Code | When | Title on every device |
| --- | --- | --- |
| `unsupported_kindle_book` | A MOBI, AZW or AZW3 book. | Kindle books can't be read here yet |
| `unsupported_ebook_drm` | A Kindle book whose PalmDOC header marks its text as encrypted. | This book is copy-protected |
| `invalid_fb2` | An FB2 that isn't well-formed XML, or whose root isn't `FictionBook`. | This FB2 book can't be opened |
| `unsupported_epub_encryption` | An EPUB or KEPUB with `META-INF/encryption.xml` (Adobe or Kobo DRM), as before. | (unchanged) |

All are 422 errors. A refusal is about the file, so no reader offers "Try again" (`bookProblem` in `ui/screens/.../Support.kt`).

## MOBI and AZW3

The decision was to read Kindle books only through a pure-JVM parser under a compatible licence, and never through a native Calibre binary. As of December 2026 no such parser keeps a book's chapters and pictures:

- **Apache Tika's `MobiParser`** (Apache 2.0) decodes PalmDOC and HUFF/CDIC text and reports encryption. Its documentation says that KF8 text "is taken as its records hold it, without reassembling skeletons and fragments", and that of a KF8 book only the HTML flow is read, not its stylesheets. It emits pictures as separate embedded documents, not linked to their place in the text. That gives a text dump of an AZW3 rather than chapters with pictures, and it pulls in the whole Tika parser stack.
- **lib-mobi** (Java, Apache 2.0) reads MOBI and AZW3 header data only, not the text.
- Libraries that convert KF8 fully are in other languages (libmobi in C under the LGPL, KindleUnpack in Python under the GPL, and Go, Dart and JavaScript parsers), so they can't run inside the server as pure JVM code.

MOBI and AZW3 are therefore tracked in [#210](https://github.com/StevenBuglione/wordperch/issues/210). The likely path is a WordPerch-owned clean-room KF8 reader: Palm database records, PalmDOC and HUFF/CDIC decompression, KF8 skeleton and fragment reassembly, resource records and the `kindle:embed` and `kindle:pos:fid` links, written into an EPUB the same way as FB2. Until then a Kindle book is refused as one, so it never fails silently.

## Fixtures and tests

`tests/fixtures/ebooks.py` writes `tests/fixtures/ebooks/` using only Python's own zipfile, stored and dated 1980-01-01. `python3 -I tests/fixtures/ebooks.py --check` fails if the committed files differ. The books are original text with flat-colour pictures:

- `orchard.epub` and `orchard.kepub.epub`: the same three-chapter book with a footnote and a picture, the second as a Kobo writes it.
- `lighthouse.fb2`, in windows-1251, with a nested section, epigraph, poem, table, emphasis, a note, a cover and an inline picture; and `lighthouse.fb2.zip`.
- `plain.azw3` and `locked.azw3`: Kindle headers without and with encryption; `broken.fb2`: malformed XML.

`EbooksTest` (server) checks:

- detection;
- that a KEPUB's chapters, text, markup and pictures equal the plain EPUB's, and that unwrapping takes only Kobo's markup;
- the FB2's chapters, headings, notes, pictures, cover, metadata and encoding;
- that conversion gives the same bytes every time, and an FB2 in a zip the same book;
- the whole prepare flow: KEPUB text block for block equal to the EPUB's, the converted copy made again the same once deleted, downloads as they came, and each refusal.

`PdfProblemTest` checks each refusal's title on the devices.

## Not yet

- MOBI and AZW3 ([#210](https://github.com/StevenBuglione/wordperch/issues/210)).
- FB3, and FB2 inside other archives (`.fb2.7z`, `.fbz`).
