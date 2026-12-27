"""Says which source a built web reader was compiled from, so nobody checks an old page by mistake.

A file beside the page would prove nothing: old compiled code can lie next to new files. The mark is therefore
compiled into main.dart.js and main.dart.wasm, and the page writes it on <html data-code>. It is made from the
app's own source instead of the commit, so it also tells uncommitted changes apart, and a commit that leaves the
app alone needs no new build.

    built_from.py write STAGE   puts the mark into a build's copy of the source
    built_from.py check WEB     fails unless every compiled file in WEB has the mark of this checkout
"""
from hashlib import sha256
from pathlib import Path
import sys

APP = Path(__file__).resolve().parent.parent
MARK = Path("lib/data/built_from.dart")
LEFT_OUT = {"studio", "experiments"}
COMPILED = ("main.dart.js", "main.dart.wasm")


def sources(app):
    for path in sorted(app.glob("lib/**/*.dart")):
        place = path.relative_to(app)
        if LEFT_OUT & set(place.parts) or place.name in ("studio.dart", "main.dart") or place == MARK:
            continue
        yield place


def mark(app=APP):
    digest = sha256((app / "pubspec.lock").read_bytes())
    for place in sources(app):
        digest.update(f"\0{place.as_posix()}\0".encode() + sha256((app / place).read_bytes()).digest())
    return "wordperch-code-" + digest.hexdigest()[:16]


def write(stage, app=APP):
    (Path(stage) / MARK).write_text(f"const builtFrom = '{mark(app)}';\n")


def strangers(web, app=APP):
    """The compiled files that are missing or come from other source."""
    wanted = mark(app).encode()
    return [name for name in COMPILED
            if not (Path(web) / name).is_file() or wanted not in (Path(web) / name).read_bytes()]


def main(task, folder):
    if task == "write":
        write(folder)
        return 0
    if old := strangers(folder):
        print(f"{' and '.join(old)} in {folder} was not compiled from this checkout. "
              "Build it with tools/dev/flutter-reader.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in ("write", "check"):
        sys.exit("usage: built_from.py write STAGE | check WEB")
    sys.exit(main(*sys.argv[1:]))
