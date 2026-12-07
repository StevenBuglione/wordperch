# WP-07 verified publication metadata

The existing EPUB preparation path now records the package title, creators, language and publisher alongside the verified edition. The web reader shows creators from that exact EPUB. The server returns those fields through its edition-scoped publication route only after checking the reader's current Kavita access. An existing edition gets this metadata on its next prepare. Catalog labels remain usable while the package metadata is absent. [EPUB package metadata](https://www.w3.org/TR/epub-33/#sec-pkg-metadata)

The stock Kavita fixture contains two books with the same title and different creators. The private edition returned its own creator and language. The other reader and an anonymous caller were denied. Chromium verified the creator in the reader before sharing a reading position to TV.

Generated metadata schedules, multi-book selection, editable overrides and import/export remain part of WP-07. The stored fields are an edition-specific source for those workflows.
