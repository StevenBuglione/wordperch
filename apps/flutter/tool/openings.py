"""Put each opening of the web reader into one script: the letters, the shared engine, one scene and the part that runs it."""
import json
from pathlib import Path
import shutil
import sys

# The first is the first a new reader sees.
SCENES = ("land", "words", "stars", "flock", "line", "paper", "popup", "peek", "light")
PARTS = ("letters.js", "engine.js", "scenes/{}.js", "run.js")


def bare(text):
    """Without comment lines and indentation. Nothing here has a template string that needs either."""
    lines = (line.strip() for line in text.splitlines())
    return "\n".join(line for line in lines if line and not line.startswith("//")) + "\n"


def assemble(web):
    source = web / "opening"
    parts = {name: [(source / part.format(name)).read_text() for part in PARTS] for name in SCENES}
    shutil.rmtree(source)
    source.mkdir()
    for name, texts in parts.items():
        (source / f"{name}.js").write_text(bare("".join(texts)))
    index = web / "index.html"
    html = index.read_text()
    # How much there is to load, so the line under the book shows real progress.
    sizes = {path.relative_to(web).as_posix(): path.stat().st_size
             for path in [web / "main.dart.js", web / "main.dart.wasm", *(web / "canvaskit").rglob("*.wasm")] if path.is_file()}
    for mark, value in (("@OPENINGS@", json.dumps(SCENES)), ("@SIZES@", json.dumps(sizes))):
        assert html.count(mark) == 1, f"Expected {mark} once in index.html"
        html = html.replace(mark, value)
    index.write_text(html)


if __name__ == "__main__":
    assemble(Path(sys.argv[1]))
