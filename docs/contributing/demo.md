# Try the reader with a disposable library

This preview runs on the Linux computer you are using. Each browser session gets its own WordPerch server and reader for 30 minutes. Start a private window and open [the local preview](http://127.0.0.1:18852/). Choose **Open the reader**, choose a reading mode, and select **Start reading**. Resume Alice’s Adventures in Wonderland, change the text size or try Focus. The library also contains Frankenstein and The Adventures of Sherlock Holmes.

## Prepare the shelf

Use the English plain text UTF-8 files for the following public-domain US editions. Download them manually once, retaining the original bytes including line endings. Place them in `~/.cache/wordperch/demo-text/`. The builder checks each digest before extracting chapters. It does not fetch books on startup.

| File | Edition | Chapters or stories |
| --- | --- | --- |
| 11.txt | [Alice’s Adventures in Wonderland](https://www.gutenberg.org/ebooks/11) | 12 |
| 84.txt | [Frankenstein](https://www.gutenberg.org/ebooks/84) | 4 letters and 24 chapters |
| 1661.txt | [The Adventures of Sherlock Holmes](https://www.gutenberg.org/ebooks/1661) | 12 |

If an edition changes, review its source and chapter boundaries before updating the pinned digest in `tools/dev/demo_library.py`. The preview generates new covers and EPUBs locally. Do not add downloaded texts to Git.

## Start and stop

You need Python 3, aiohttp 3.14.5, Bubblewrap, FFmpeg with drawtext, tar, zstd and a [Linux bundle built from this checkout](../../deploy/server-manager.md#build-the-file). Use only a trusted local build. The tool unpacks and executes its contents.

```sh
uv run --with aiohttp==3.14.5 python tools/dev/demo --bundle target/bundles/your-local-bundle.tar
```

Pass `--cache DIRECTORY` to select a different folder of texts. Stop the server with Ctrl+C. A session cookie identifies a temporary server, with up to four concurrent sessions. The gateway discards server cookies, substitutes the synthetic reader and restricts writes to reading actions. No real library, provider account, personal key or administrative password is needed. Private browsing limits the local data left when you close the window.

## Before any public deployment

Keep this service bound to loopback. Do not expose it through a tunnel. The local sandbox shares the host network and temporary files can remain after a forced shutdown. Public hosting needs a separate reviewed deployment with a dedicated origin, TLS, blocked outbound connections, private backend ports, isolation from the host network, strict resource and request limits, reliable cleanup after crashes, privacy disclosures and review of rights for the territories served. Keep individual reading choices out of analytics and access logs. Test two independent browser sessions and expiry after each deployment change.

## Verify locally

Run `python3 tools/dev/test_demo.py` for the content and route rules. In the environment with aiohttp, run `python3 tests/integration/demo_preview.py BUNDLE TEXT_DIRECTORY` to check two synthetic readers, denied access, three books per session and independent expiration. The test creates its own loopback listener and sealed temporary home.
