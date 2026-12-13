# WordPerch 2.0 fixture lab

Run `python3 tests/fixtures/generate.py "$(mktemp -d)/fixture"` from the repository root. The output directory must not exist. Run `python3 -m unittest discover -s tests/integration` to verify the archive fingerprints, reading anchors and spoiler boundaries. Original text, artwork and test records in this directory may be used under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

- `reading.json` declares the expected v2 resource text and UTF-16 ranges. The resource-local starting point for “red” is 4, offset 2 splits the book emoji, and the repeated “The bell rang.” resolves to two distinct locations. Chapter 1 covers through offset 40. A seek to chapter 3 grants no new confirmed coverage.
- `sha256.json` fixes the original archive fingerprints. The generator uses a fixed ZIP timestamp, input order and uncompressed entries. The identical copy deliberately has a different path. The two editions of the original deliberately have the same EPUB identifier. The title collision has a distinct identifier and hash.
- `library.json` specifies the household grants. The live runner resolves upstream numeric IDs from the actual scan. Grant decisions must use the upstream identity, not the fixture path, an EPUB hash or a display title. A second test instance may seed the same books and allocate the same numeric IDs.
