# One more page

A 32-second website film follows The River Gate through four layouts of the Flutter reader. It pairs interactions recorded in Studio with an AI-generated illustration created for this preview, an original synthesized score, and timed type. All books, reading histories and chat examples are fixtures. The TV uses keyboard equivalents of remote input. Store listings need separate native captures.

## Rebuild the film

Use Linux with Chromium on the path, FFmpeg, Python and uv. The capture script starts its own loopback Studio server and disposable browser. No provider or real library is required.

```sh
tools/dev/flutter-review build
uv run --with playwright==1.66.1 playwright install ffmpeg
uv run --with playwright==1.66.1 python tools/trailer/capture.py
uv run --with pillow==13.0.0 --with numpy==2.5.5 python tools/trailer/render.py
```

Play `target/trailer/wordperch.mp4`. Keep footage and exports under `target/trailer`. Edit `interact` in `capture.py` to change a gesture, `scene` and `SHOTS` in `render.py` for the choreography, or `score.py` for the music. Each video offset counts back from the end of the recording. Re-render without recapturing after editing the presentation.

| Time | Picture | Sound |
| --- | --- | --- |
| 0–3 s | A moonlit river. “Just one more page.” | A rising arpeggio |
| 3–7 s | Desktop. A tap on Resume fills the frame with the book. | Bass and pulse enter |
| 7–11 s | Tablet. Turn a page and bring back the controls. | Change chords on the turn |
| 11–15 s | Phone. Start Focus as “One word at a time” appears. | A beat for the type |
| 15–19 s | Phone. Press play in Listen. | Animated levels follow the score |
| 19–23 s | The sample chat and notebook side by side. | Continue the theme |
| 23–27 s | TV. Move to Focus and open it. | An upward sweep |
| 27–29 s | Bring the displays together. | Resolve the rhythm |
| 29–32 s | “WordPerch. Your books. Three ways to read.” | Fade out |

Check every cut after recording. New layouts can move controls, so check each tap and the loading frames. Review the [rights checklist](../../docs/legal/us-launch-review.md) before any public use. Keep the website transcript synchronized with the film.
