# Reading comics and manga

**Implementation record · December 14, 2026 · [#125](https://github.com/StevenBuglione/wordperch/issues/125).** CBZ, CB7 and CBR comics open in every WordPerch reader, page by page, built on the page pipeline of [PDF reading](pdf-reading.md). Manga reads right to left. Two pages sit side by side where the screen is wide, and the end of an issue offers the next one in its series. The server code is `services/server/src/main/kotlin/wordperch/server/content/Comic.kt`; the readers are `ui/screens/.../reader/Comic.kt` and `ui/screens/.../tv/TvComic.kt`.

## Server ingestion

| Step | Behaviour |
| --- | --- |
| Archives | Preparing a book reads its first bytes. A 7z archive is read with [Apache Commons Compress](https://commons.apache.org/proper/commons-compress/) 1.27.1 and XZ 1.10, a RAR with [junrar](https://github.com/junrar/junrar) 7.5.5 (under the UnRAR licence, which allows extracting RAR archives but not making them), and a zip with the JDK's own zip, all pure Java with no native programs. A zip is a comic only when it isn't an EPUB and holds a picture. junrar reads RAR up to version 4; a RAR 5 archive, or one with a password, is refused as `unsupported_comic_archive`. WebP pages are read with TwelveMonkeys ImageIO 3.12.0. |
| Pages | The archive's JPEG, PNG, GIF, WebP and BMP pictures, in natural name order (`page2` before `page10`). Other files, hidden files and `__MACOSX` copies are ignored, as is a picture that can't be read. Each page is an empty chapter, `comic-page-<n>`, numbered from 1. The text version is `wp-comic-1`. |
| ComicInfo.xml | Series, Number, Title, Writer, LanguageISO and Manga are read, with no document types or outside entities. `Manga=YesAndRightToLeft` makes the comic right to left. The title is the file's Title, or "Series #Number". |
| Size | Originals of any format may be up to 512 MiB, kept and backed up as EPUBs and PDFs are; EPUBs and PDFs still stop at 32 MiB. An issue has at most 2,000 pages of up to 64 MiB each and 120 megapixels each (`comic_page_limit`). |
| 7z and RAR | These can't be read at one page without unpacking everything before it, so preparing the issue also keeps each page's bytes under `staging/pages/<digest>/src/`. A CBZ is read in place. |
| Catalog | Books whose files are `.cbz`, `.cb7`, `.cbr`, `.zip`, `.7z` or `.rar` count as readable. |
| Layout | `ReadingCopy.layout` and `DisplayBookOpen.layout` are `comic`. `PdfLayout` adds `comic`, `direction` (`ltr` or `rtl`), and the ComicInfo `series` and `number`. |

### Refusals

| Code | When |
| --- | --- |
| `invalid_comic` | The archive can't be read, or has no pages. |
| `unsupported_comic_archive` | A RAR 5 archive, or one with a password. |
| `comic_page_limit` | Too many pages, or a page too large to draw. |

All three are 422 errors, shown with their own title on every device (`bookProblem`).

## Pages

Pages use the PDF routes: `GET /api/v2/editions/{edition}/pages` for the layout and `GET …/pages/{page}?width=` for a page, with the same widths, `ETag`, 304s and cache. A page is drawn as a JPEG on white, scaled down in halves for smooth lines, and never larger than the archive's own picture.

## Reading

| Piece | Behaviour |
| --- | --- |
| Screens | **Single page** shows one page. **Two pages** shows the cover alone, then pairs. A page wider than it is tall by a tenth is a spread and always shows alone, and a page left without a partner before one shows alone too. **Scroll** puts the pages one under another, up to 900 dp wide. |
| Defaults | Two pages on a tablet in landscape, in the browser and on a TV; single page on a phone and a portrait tablet. |
| Direction | Left to right, or right to left as ComicInfo says. Right to left, the pages turn the other way and a pair's first page is on the right. |
| Display | **Reading direction** (Left to right, Right to left) and **Layout** (Single page, Two pages, Scroll; no Two pages on a phone, no Scroll on a TV). Both are kept on the device for the series ComicInfo names, or for the book when it names none. |
| Phone and tablet | Swipe turns. A tap on the outer thirds turns, the left side going on for right to left, and the middle shows or hides the bar. Pinch zooms; double-tap zooms to 2× and back, and dragging moves around while zoomed. |
| Web | The same, plus the arrow keys (the left arrow goes on for right to left), Space and Page Up/Down, and Ctrl or Cmd with the wheel to zoom. |
| TV | Left and right turn the way the comic reads. Select zooms the screen in steps (1.5×, 2×, 3×, then back), starting at the top of the first page; arrows move around while zoomed, and Back shows the whole screen again. Down opens Display. |
| Bookmarks | The ribbon bookmarks the page (`comic-page-<n>`, offset 0); the list goes to a bookmarked page. A TV shows them read-only. There are no highlights: a comic has no text. |
| Progress | The first page on screen is saved as the checkpoint once it has stayed a moment, so other devices open there. The percentage is the page's place in the issue. |
| Completion | The issue is one chapter. Reaching the end saves the last page as the place and completes the issue as a chapter (`page` on touch devices, `tv` on a TV). The server refuses unless the request names the last page and the saved place is on it. |
| Next issue | After the last page comes the end of the issue. `GET /api/v2/books/{id}/next-issue` (and its `display` twin) gives the next book in the library's series order. When the library keeps the book on its own, it uses the series and number ComicInfo gives, and finds the next number among books in that series or titled after it ("Series #2", "Series 002"). **Read next issue** opens it; with none, the screen says it's the last issue in the library. |
| Offline | **Keep on this device** keeps a comic whole on a phone, tablet or browser: its layout, every page drawn at the narrowest width that covers the device's window, its place and the next issue as it stood. A comic is kept whole or not at all. Without the server it opens from those; the page read is kept and sent on reconnect, ordered by page against other devices' places, and an issue read to its last page is completed then. A TV keeps nothing. While the library is down, a comic the reader opened before still opens as pages from the server's kept original, as [offline reading](offline.md) describes. |

## Render scenes

`ui/catalog` reads the fixtures with the JDK zip and junrar: `reader-comic` (pages 2–3 side by side, or page 2 on a phone), `reader-comic-spread` (the spread alone), `reader-manga` (right to left), `reader-comic-display`, `reader-comic-zoom` (TV only), `reader-comic-end` (Next issue) and `reader-manga-end` (the last issue). Each renders on phone, tablet and TV, and with `WP_LIVE` in phone landscape and the browser as well.

## Fixtures

`tests/fixtures/comics.py` writes `tests/fixtures/comics/` from `comics.json`, drawing every page from flat shapes with no real comic art, and writing the archives by hand with stored entries and no dates. `python3 -I tests/fixtures/comics.py --check` fails if the committed files differ.
- `sky-harbor-1.cbz`: ten pages stored out of natural order, a spread on page 5, a `__MACOSX` copy and a text file.
- `sky-harbor-2.cb7`: four pages.
- `lantern-alley-1.cbr`: a five-page manga, right to left, with a spread on page 3, in a folder.

`OfflineComicTest` (shared UI) keeps a comic at the device's width, keeps nothing when a page fails or the device is full, removes the pictures with the book, and sends a place read offline, completing the issue when it is the last page. The `offline-comic` scene (phone, tablet, phone landscape and the web) opens a kept comic while the server refuses all of it.

`ComicTest` (server) reads each through its library and through a library's prepare flow, and checks pages, completion, bookmarks, downloads and the next issue. `ComicTest` (reader) checks screens, turning and what a series keeps.

## Not yet

- RAR 5 archives: junrar reads RAR up to version 4.
- Reading a run of issues as one continuous scroll.
