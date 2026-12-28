# WordPerch guide and downloads

Build the static site from the repository root with `uv run docs/site/build.py`. Serve only the generated directory.

```sh
python3 -m http.server 18851 --bind 127.0.0.1 --directory target/site
```

Open [the local site](http://127.0.0.1:18851/). The default build points to source instructions. Use the local HTTP server for full-text search. The navigation, reader mode switch and search use local files. Edit the guides in `build.py` and the overview in `home.html`.

For a local preview with [the disposable demo](../contributing/demo.md) and [a rendered film](../../tools/trailer/README.md), run the following after preparing both.

```sh
uv run docs/site/build.py --demo http://127.0.0.1:18852/ --film target/trailer/wordperch.mp4
```

For a hosted build, generate into a fresh output directory with `--out`. Omit the loopback demo address. Only add a reviewed HTTPS demo after hosting and privacy checks. Publish the generated files alone. Keep fonts with their licenses. Confirm support and privacy contacts before launch. Replace the source-only download message with verified signed release assets only after release approval.

The public screenshots come from the synthetic Studio reader at build 301, commit `7ac880811`. Refresh all three modes and desktop together from Studio when the design changes. Never use private library captures.


## Generating the reference

The build reads Git-tracked Markdown from `docs/`, `deploy/`, `apps/`, `design/`, `tests/` and `tools/`, plus the project README and privacy guide. It includes technical material and labels historical plans. The contributor agent instructions, plugin scaffolding templates and private captures are outside this set. Only Git-tracked PNG and JPEG images in `docs/images/` are copied alongside the site assets. Check every new page and image for secrets, private examples and rights before publication.

Use `uv run docs/site/build.py --watch` during editing. Changes to tracked Markdown, the shelf catalog and site presentation files refresh the static output. Refresh the page in the browser. Stage a new Markdown file to include it. A fresh build updates the source revision links. The plugin directory reads `plugins/shelf/shelf.json`. The implementation and qualification records take priority over archived plans. No provider is contacted when building the site.

Run `uv run --with playwright==1.66.1 python tests/integration/docs_site.py` after generating the site. It checks internal targets and fragments across the reference, search navigation, mobile and desktop layouts, plugin disclosure, mode switching and trailer playback when a movie is present.
