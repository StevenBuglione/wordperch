# Your own fonts and the page's fine layout

[#144](https://github.com/StevenBuglione/wordperch/issues/144). Readers can read in typefaces of their own, and fine-tune how Page sets a paragraph.

## Your fonts

Settings → Reading → **Your fonts** on a phone, tablet or the web adds TTF, OTF, WOFF and WOFF2 files.

| Step | What happens |
| --- | --- |
| Upload | `POST /api/v2/me/fonts?name=…` takes the raw file. Anything over 10 MB is refused before it's read (`font_too_large`, 413). The app checks the size first and suggests WOFF2 or a subset for a large CJK font. |
| Check | `wordperch_content::fonts` (`crates/content/src/fonts`) turns every upload into one plain OpenType file. WOFF tables are inflated. WOFF2 is unpacked with Google's Brotli decoder, and its transformed `glyf`, `loca` and `hmtx` tables are rebuilt. Unpacking stops at 48 MB. The result is then parsed as TrueType or CFF, by FontBox's rules (`fonts/fontbox`), and its glyphs, Unicode map and name must be there. Font collections (`.ttc`) are refused with their own code. Anything else that doesn't parse is `font_unreadable` (422). |
| Keep | `reader_font` (V71) holds the checked bytes with the family, style, weight, slant, whether it's variable, and which writing systems it covers. The same file twice is the font already there. A reader may keep 40 files and 200 MB. |
| Sync | `GET /api/v2/me/fonts` and `GET /api/v2/display/me/fonts` list them. `…/fonts/{id}` serves the bytes as `font/ttf` or `font/otf` with `Cache-Control: no-store`. Each device builds a font family from a reader's files that share a family name, so Regular, Italic and Bold upload as one typeface. |
| Change | `PUT /api/v2/me/fonts/{id}` renames the typeface (every file in the family). `DELETE` removes one file. A TV can list and read in the fonts but has no route to change them. |

A phone, tablet or browser keeps each font file it has read, with the reader's list of fonts, among the books it keeps for reading offline ([#93](https://github.com/StevenBuglione/wordperch/issues/93)). An offline page is still set in the typeface it was chosen in. A file's ID always names the same bytes, so a kept copy never goes stale, and files removed on the server go from the device at the next refresh. A TV keeps no books, so it keeps no fonts either.

A book keeps its typeface by name and by its files' IDs. A renamed typeface stays chosen on every device and in every book, and a new typeface that later takes the old name isn't mistaken for it. When all of a typeface's files are gone, its books are set in Newsreader again.

Each device loads the bytes with Flutter's `FontLoader` under the file's ID (`apps/flutter/lib/data/reader_fonts.dart`).

### Licences and privacy

- Fonts are for the reader's own use. The sheet says to add only fonts they have the right to use.
- Every query names the reader, so another reader, the owner and other apps can't list or fetch them.
- They're left out of `wordperch.json` exports, `backup export-since` and Kavita.
- Deleting the profile removes them with the reader's other records.
- Fonts live in the server's database, so the household backup keeps them. `wordperch rollback` brings fonts added since along. A household restore from a snapshot doesn't, and the reader uploads the font again.

## The page's fine layout

Display in a book, and Settings → Reading for every book, set:

| Control | Presets | Custom |
| --- | --- | --- |
| Line spacing | Compact, Normal, Relaxed, Airy | 80–180% |
| Paragraph spacing | **Book**, None, Small, Large | 0–3 em |
| First-line indent | **Book**, 1 em, 1.5 em, 2.5 em | 0–4 em |
| Margins | Narrow, Normal, Wide | 8–120 pt side margin; the line narrows as it grows |
| Letter spacing | Tight, Normal, Loose, Looser | −5% to +20% |
| Word spacing | Normal, Wide, Wider | −10% to +60% |
| Alignment | Left, Justified, with Hyphenation where the platform breaks words (Android) | — |

- **Defaults.** Every control starts where the book is already set: Book for paragraph spacing and indent, and Normal for the rest. A change overrides only that property.
- **What "Book" means today.** WordPerch sets a book from its structure: headings, epigraphs, emphasis and pictures. It doesn't apply the publisher's own CSS yet, so Book means that setting.
- **Indents.** A chapter's first paragraph, headings and epigraphs are never indented.
- **Word spacing.** Flutter's `wordSpacing`, scaled to the font size.
- **Where choices are kept.** Choices live on the device, per book with a device default, like the rest of Display: Use for every book, and Use default.
- **Which views use them.** Page applies them in scroll and pages, and so does the TV reader. Focus and Listen keep their own layout.
- **The TV.** Its Display steps through each control's presets with the remote. Custom values are set on touch screens and the web.
- **Reading time.** Time-left estimates count words, so layout never changes them.
- **Tap targets.** The custom stepper's buttons are 48 dp.

## Checks

| Test | What it checks |
| --- | --- |
| Format vectors | `crates/content/tests/vectors.rs` (`fonts_are_checked_and_normalised_as_recorded`) reads TrueType, CFF, CFF2 and variable fonts, a synthetic Han font with a composite glyph, WOFF and both kinds of WOFF2, the synthetic corpus in `tests/fixtures/formats.py` and damaged copies of each. Every result must match the recorded vector byte for byte (`./tools/verify fixture-parity`). |
| Conformance | `adding fonts` (`crates/conformance/src/suite/settings.rs`) uploads every format, refusals in order, duplicates, file names, the TV and the limit, and checks the replies and rows. |
| Flutter | `apps/flutter/test/reader_fonts_test.dart` and `reader_layout_test.dart`: uploading, renaming and removing fonts, defaults, presets, custom values, older stored values, a book's own look, and the words for sizes and problems. |

Test fonts come from [`tests/fixtures/fonts.py`](../../../tests/fixtures/fonts.py). They're a subset of Inter and synthetic fonts. The Playground's Harbor Display is an open-licence cut of Newsreader, kept with its licence.
