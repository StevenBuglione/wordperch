# WordPerch guide and downloads

Build the static site from the repository root with `python3 docs/site/build.py`. Serve only the generated directory.

```sh
python3 -m http.server 18851 --bind 127.0.0.1 --directory target/site
```

Open [the local site](http://127.0.0.1:18851/). The default build points to source instructions. It needs neither a domain nor a running server. The navigation, reader mode switch and search use local files. Edit the guides in `build.py` and the overview in `home.html`.

For a local preview with [the disposable demo](../contributing/demo.md) and [a rendered film](../../tools/trailer/README.md), run the following after preparing both.

```sh
python3 docs/site/build.py --demo http://127.0.0.1:18852/ --film target/trailer/wordperch.mp4
```

For a hosted build, generate into a fresh output directory with `--out`. Omit the loopback demo address. Only add a reviewed HTTPS demo after hosting and privacy checks. Publish the generated files alone. Keep fonts with their licenses. Confirm support and privacy contacts before launch. Replace the source-only download message with verified signed release assets only after release approval.

The public screenshots come from the synthetic Studio reader at build 301, commit `7ac880811`. Refresh all three modes and desktop together from Studio when the design changes. Never use private library captures.

After building, run `uv run --with playwright==1.66.1 python tests/integration/docs_site.py` with Chromium on the path. The test starts its own local server and checks links, layouts, mode previews, guide filtering and optional movie playback.
