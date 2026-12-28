# A 33-second tour of WordPerch

The website trailer follows one book, The River Gate, through the real Flutter reader with disposable Studio data. It uses a synthesized instrumental score and short on-screen instructions. The public site includes a text transcript. These recordings simulate display sizes and input. Store previews need separate native captures.

## Make a cut

Use Linux with Chromium, FFmpeg, Python and uv. Start in the repository root. The scripts use loopback and a temporary browser profile. They never connect to the household server.

```sh
tools/dev/flutter-review build
uv run --with playwright==1.66.1 playwright install ffmpeg
uv run --with playwright==1.66.1 python tools/trailer/capture.py
uv run --with pillow==13.0.0 --with numpy==2.5.5 python tools/trailer/render.py
```

Open `target/trailer/wordperch.mp4`. The recordings, title plates and music stay in `target/trailer`. To change the choreography, edit `interact` in `capture.py`. Edit `SHOTS` in `render.py` for the captions, frame sizes and lighting. Each cut lasts six seconds and the end title lasts three. Re-render without recapturing when changing only the presentation.

| Time | Screen and action | Visual and sound |
| --- | --- | --- |
| 0–6 s | Desktop library. Click Resume. | Start on the cover, then open the spread as the bass enters. |
| 6–12 s | Tablet. Turn the page and tap to reveal controls. | Warm background and a new chord. |
| 12–18 s | Phone. Start Focus. | Single words replace the spread. The pulse continues. |
| 18–24 s | Phone. Start Listen and skip ahead. | Keep the phone in place as the cover and transport return. |
| 24–30 s | TV. Choose Focus and press Select. | Expand to widescreen and follow the remote focus. |
| 30–33 s | WordPerch mark and title. | Fade out the score. |

Check every shot after changes to the reader. A new layout can move a tap target. Watch for blank loading frames, clipped words, synthetic content with unclear rights, and any display of account or machine information. Do not publish until the owner approves the final render.
