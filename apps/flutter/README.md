# WordPerch for Flutter

[Studio guide](../../docs/contributing/studio.md) · [Architecture](../../docs/contributing/flutter-architecture.md) · [Shipping client checks](../../docs/contributing/flutter-client.md)

Make a design change in [the reader](lib/reader) or the [shared kit](lib/ui). Studio mounts the same [application](lib/reader/application.dart) with a disposable sample library. The connected reader uses the Rust service. Keep UI changes in one place.

## Iterate locally

Run from the repository root with the locked Flutter SDK.

```bash
tools/dev/flutter-review dev 'display=web&scene=home'
```

Change a widget and press **r** to hot reload. Press **R** to restart the sample session. The development browser uses the available viewport. Use the full workspace for fixed display sizes, touch insets, TV mode, appearance comparisons and guided interactions.

```bash
tools/dev/flutter-review build
python3 -m http.server 19782 --bind 127.0.0.1 --directory apps/flutter/build/review
```

Open [Studio](http://127.0.0.1:19782/), [TV](http://127.0.0.1:19782/#display=tv&scene=home), or [a draft on iPad](http://127.0.0.1:19782/#display=tablet&scene=draft). Use the reader directly, choose a journey and press Play, or step through one action at a time. Gallery renders all twelve displays. Capture keeps a local reference for Compare. Copy link shares the initial setup and completed journey step. Reset discards edits. Use synthetic text only.

- [Review shell](review) owns display controls. Use `tools/dev/flutter-review assemble` for shell-only changes after a Studio build.
- [Catalog](lib/studio/catalog.dart) defines entry routes and journey expectations. [Presets](lib/presets.dart) define size and safe areas. [Fixtures](lib/studio) provide local responses. The web review uses local fonts and CanvasKit with a CPU fallback on WebKit.
- [Experiments](lib/experiments/README.md) retain historical interactions. They are outside both application dependency graphs.
- The optional owner-only Tailscale review uses `tools/dev/flutter-review start`, `status` and `stop`. Starting the review stages a copy of the compiled bundle. Treat it as a separate deployment.
- Build the connected browser client with `tools/dev/flutter-reader`. Follow the [native guide](../../docs/contributing/flutter-client.md#native-checks) for Android, TV and Apple builds. Release staging removes the Studio source, experiments and sample covers.

## Verify a batch

Use focused tests while editing. Run `tools/dev/flutter-review check` once for the integrated change. The browser checks require Python Playwright, Pillow, Chromium and WebKit. Use a loopback Studio server and store captures outside the repository.

```bash
tools/dev/sealed-test python3 tests/integration/flutter_review.py http://127.0.0.1:19782/ --output /tmp/studio-current
tools/dev/sealed-test python3 tests/integration/flutter_editor.py
```

Use `--workspace` for host controls alone, `--engine webkit` for WebKit, or `--devices phone tv --scenes reader focus --journeys 'Focus reading'` for targeted checks. An empty `--journeys` or `--scenes` skips that group. To compare stable direct entry screens against a local capture, use `--baseline /tmp/studio-reference` with the same engine, fonts and display sizes. Animated and time-dependent content needs manual review. See the [verification record](../../docs/contributing/studio.md#verification-record) for coverage and limits.
