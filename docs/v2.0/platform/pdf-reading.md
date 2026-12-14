# Reading PDFs

**Implementation record · December 14, 2026 · [#124](https://github.com/StevenBuglione/wordperch/issues/124).** A PDF from the library opens in every WordPerch reader as reading text, like an EPUB. Page, Focus, Listen, notes and progress then work without anything PDF-specific in the clients. The code is `services/server/src/main/kotlin/wordperch/server/content/Pdf.kt`. It uses [Apache PDFBox](https://pdfbox.apache.org/) 3.0.8 on the server.

## Server ingestion (this slice)

| Step | Behaviour |
| --- | --- |
| Format | Preparing a book reads its first bytes. A file with `%PDF-` in its first 1024 bytes is read as a PDF; anything else must be an EPUB. Catalog books whose files are `.pdf` count as readable. |
| Chapters | One chapter for each top-level outline entry that leads to a page, from that page up to the next entry. Pages before the first entry form a chapter of their own. A PDF without an outline is read in groups of 10 pages. A chapter's resource is named `pdf-pages-<first>-<last>`, numbered from 1. |
| Text | PDFBox's text layer, in reading order. PDFBox's own spacing rules decide where paragraphs end. The lines of a paragraph are joined, and a word broken by a hyphen at a line's end (`light-` / `house`) is joined back up. A page number alone on a page's first or last line is dropped. Whitespace is collapsed and paragraphs are joined by a blank line, exactly as in an EPUB chapter. The text version is `wp-pdf-text-1`. |
| Titles | A chapter from the outline begins with its outline title, which is inserted only when the page doesn't already start with it. The chapter's markup marks it as a level-1 heading, so the reader names the chapter by it. |
| Metadata | The document's title and author, and its catalog language. |
| Original | The original PDF is kept by its digest, as an EPUB is. It is stored under the same `originals/<digest>.epub` name, so backups with originals cover PDFs unchanged. `GET /api/v2/editions/{edition}/content` serves it as `application/pdf` with the filename `book.pdf`, for reading in its original layout. |

### Refusals

| Code | When |
| --- | --- |
| `pdf_without_text` | The pages have almost no text: fewer than 32 letters, or fewer than 4 per page, outline titles not counted. Scans and pictures of pages land here. There is no OCR in this slice. |
| `unsupported_pdf_encryption` | The PDF needs a password to open. A PDF locked only against editing still reads. |
| `invalid_pdf` | PDFBox can't read the file, or it has no pages. |
| `pdf_text_limit` | More than 5,000 pages, or more than 8 Mi characters of text. |

All four are 422 errors. Files are limited to 32 MiB, as EPUBs are.

## Fixtures

`tests/fixtures/pdfs.py` writes `tests/fixtures/pdf/text.pdf` and `scanned.pdf` from `tests/fixtures/pdf.json`, without a PDF library, so their bytes never change. `python3 -I tests/fixtures/pdfs.py --check` fails if the committed files differ.
- `text.pdf`: four pages, an outline with two chapters, running page numbers and a hyphenated line break.
- `scanned.pdf`: two pages that are only pictures.

`PdfTest` and `PdfLibraryTest` read them through PDFBox and through a library's prepare flow.

## Not yet

- **Client states:** a clear "This PDF has no text to read" in every reader instead of a general preparation failure. That is the next slice.
- **Original layout in the reader:** page images, zoom, fit-to-width, and paging a scanned PDF. Today the original is only offered for download.
- **Positions, bookmarks and highlights on PDF pages:** they work on the extracted text, not on page coordinates.
