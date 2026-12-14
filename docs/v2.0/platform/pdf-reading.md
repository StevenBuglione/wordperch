# Reading PDFs

**Implementation record · December 14, 2026 · [#124](https://github.com/StevenBuglione/wordperch/issues/124).** A PDF from the library opens in every WordPerch reader. A PDF with a text layer reads as text by default, like an EPUB, so Page, Focus, Listen, notes and progress work unchanged; the reader can switch it to its original printed pages. A scanned PDF opens in its original pages only. The code is `services/server/src/main/kotlin/wordperch/server/content/Pdf.kt`. It uses [Apache PDFBox](https://pdfbox.apache.org/) 3.0.8 on the server.

## Server ingestion

| Step | Behaviour |
| --- | --- |
| Format | Preparing a book reads its first bytes. A file with `%PDF-` in its first 1024 bytes is read as a PDF; anything else must be an EPUB. Catalog books whose files are `.pdf` count as readable. |
| Chapters | One chapter for each top-level outline entry that leads to a page, from that page up to the next entry. Pages before the first entry form a chapter of their own. A PDF without an outline is read in groups of 10 pages. A chapter's resource is named `pdf-pages-<first>-<last>`, numbered from 1. |
| Text | PDFBox's text layer, in reading order. PDFBox's own spacing rules decide where paragraphs end. The lines of a paragraph are joined, and a word broken by a hyphen at a line's end (`light-` / `house`) is joined back up. A page number alone on a page's first or last line is dropped. Whitespace is collapsed and paragraphs are joined by a blank line, exactly as in an EPUB chapter. The text version is `wp-pdf-text-1`. |
| Titles | A chapter from the outline begins with its outline title, which is inserted only when the page doesn't already start with it. The chapter's markup marks it as a level-1 heading, so the reader names the chapter by it. |
| Metadata | The document's title and author, and its catalog language. |
| Original | The original PDF is kept by its digest, as an EPUB is. It is stored under the same `originals/<digest>.epub` name, so backups with originals cover PDFs unchanged. |
| Scans | A PDF with almost no text (fewer than 32 letters, or fewer than 4 per page, outline titles not counted) is a scan. It gets one empty chapter per page, `pdf-page-<n>`, and is read only as pages. Its reading percentage is the page's place in the book. There is no OCR. |
| Layout | `ReadingCopy.layout` and `DisplayBookOpen.layout` are `pdf` for a text PDF, `pdf-scan` for a scan and absent for an EPUB. |

### Refusals

| Code | When |
| --- | --- |
| `unsupported_pdf_encryption` | The PDF needs a password to open. A PDF locked only against editing still reads. |
| `invalid_pdf` | PDFBox can't read the file, or it has no pages. |
| `pdf_text_limit` | More than 5,000 pages, or more than 8 Mi characters of text. |

All three are 422 errors. Files are limited to 32 MiB, as EPUBs are.

## Original pages

| Piece | Behaviour |
| --- | --- |
| Layout | `GET /api/v2/editions/{edition}/pages` (and `/api/v2/display/editions/{edition}/pages` for a TV) gives `PdfLayout`: whether the PDF has text, the widths pages are drawn at (480, 720, 1080, 1440 and 2160 pixels), and each page's size in points, chapter and the offset in that chapter where its text begins. A place in the text and a page convert both ways, so switching between Text and Original keeps the reader's place. |
| Images | `GET …/pages/{page}?width=` draws a page with PDFBox, as PNG for a text PDF and JPEG for a scan, no taller than 6,480 pixels. Two pages are drawn at a time. Drawn pages and the layout are kept under `staging/pages/<digest>/`, so each is drawn once. The `ETag` names the book, page, width and drawing version; a matching `If-None-Match` gets 304. Responses are `private, max-age=604800`. Unknown widths are `invalid_page_request` (422), pages past the end are `page_not_found` (404) and an EPUB is `not_a_pdf` (422). |
| Choosing a width | Each client asks for the smallest width that covers the page at the screen's density. The next page is fetched ahead. |
| Phone and tablet | Pages fit the width and scroll down. Pinch zooms, and double-tap toggles between fitting the width and fitting the whole page. |
| Web | The same pages; Ctrl or Cmd with the wheel, or a trackpad pinch, zooms. |
| TV | One page at a time, fitting the screen. Select zooms in steps (1.5×, 2×, 3×, then back to the whole page) starting at the top of the page; arrows pan while zoomed and turn pages otherwise. Down opens Display, and Back returns to the whole page before it leaves. |
| Text or Original | For a text PDF, Display has a Show choice, Text or Original, kept per book on each device. Text is the default. A scan shows only Original. |
| Progress | The page in view is saved as a checkpoint at the start of its text, so progress, Continue reading and the other devices follow it. |
| Offline | A scan can't be saved for offline reading yet; saving it says so. A text PDF saves its text. |

## Download original

Book Details has an **Original file** section on phone, tablet and web, but not on a TV. **Download original** asks `POST /api/v2/editions/{edition}/content-link` for a one-time link and opens it in the device's browser. `GET /api/v2/editions/{edition}/content?ticket=` serves the file once, within five minutes, as an attachment named after the book's title (`.pdf` or `.epub`). It works for every book, EPUB or PDF.

## In the readers

Every reader opens a PDF like any other book. The browser, phone, tablet and iPhone open it through `prepare` and the TV through `display/books/{id}/open`, and both run the same server preparation. A refusal is about the file, so no reader offers "Try again". Each shows its own title and explanation instead (`ui/screens/.../Support.kt`, `bookProblem`):

| Code | Title |
| --- | --- |
| `unsupported_pdf_encryption` | This PDF is locked |
| `invalid_pdf` | This PDF can't be opened |
| `pdf_text_limit` | This PDF is too long to read here |

Saving such a book for offline reading gives the same reason, not a connection error. `PdfProblemTest` checks the mapping.

## Render scenes

`ui/catalog` draws the fixtures with PDFBox for these scenes: `reader-pdf-original` (a text PDF as Original, phone, tablet and TV), `reader-pdf-display` (the Show choice), `reader-pdf-zoom` (TV, zoomed once), `reader-pdf-scan` (a scan) and `book-details` (Download original, not on TV). `OriginalTest` checks the width choice, page placement, TV zoom steps and panning limits.

## Fixtures

`tests/fixtures/pdfs.py` writes `tests/fixtures/pdf/text.pdf` and `scanned.pdf` from `tests/fixtures/pdf.json`, without a PDF library, so their bytes never change. `python3 -I tests/fixtures/pdfs.py --check` fails if the committed files differ.
- `text.pdf`: four pages, an outline with two chapters, running page numbers and a hyphenated line break.
- `scanned.pdf`: two pages that are only pictures.

`PdfTest` and `PdfLibraryTest` read them through PDFBox and through a library's prepare flow.

## Not yet

- **Highlights and notes on original pages:** they work on the text, not on page coordinates. Switch to Text to make them.
- **Offline scans:** page images aren't kept on the device.
- **OCR** for scans.
