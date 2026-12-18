"""Build a local WordPerch server image for the image checks (#270).

    python3 -I tests/integration/server_image.py                      # this checkout's server
    python3 -I tests/integration/server_image.py --revision 1a2b3c4d  # the server an older commit built

It prints the local tag it made, for upgrade_restore.py, portable_restore.py and flutter_container.py. The base is the
Nix image (`nix build .#wordperch-image`, decision D10): the server with a shell, the CA bundle and the time zones.
With --revision it is that commit's own `.#wordperch-image`, built from a disposable `git archive` of it. The web reader
goes in /opt/wordperch/web: this checkout's `tools/dev/flutter-reader` build, whichever server the image runs. Nothing
is pulled: the base comes from Nix and `docker build` adds files only. Images are tagged
`localhost/wordperch-test:<kind>-<random>`; remove them with `docker image rm` when done.
"""
from argparse import ArgumentParser
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tarfile import open as open_tar
from tempfile import TemporaryDirectory, TemporaryFile
from uuid import uuid4

sys.path.insert(0, str(Path(__file__).resolve().parent))
from servers import ROOT, server_kind  # noqa: E402

# Where the Dockerfile's image kept the reader, so the checks' paths stay as they were.
LAYER = """FROM {base}
COPY --chown=0:0 web /opt/wordperch/web
"""


def flake(work, revision):
    """A flake reference to the server's sources: this checkout's, or [revision]'s in a disposable copy of it."""
    if not revision:
        return subprocess.run([ROOT / "tools/dev/rust-flake", "source"], check=True, capture_output=True,
                              text=True).stdout.strip()
    shown = subprocess.run(["git", "show", f"{revision}:flake.nix"], cwd=ROOT, capture_output=True, text=True)
    if shown.returncode or "wordperch-image" not in shown.stdout:
        sys.exit(f"{revision} has no server image (.#wordperch-image): supply the images yourself.")
    source = work / "source"
    source.mkdir()
    with TemporaryFile() as stream:
        subprocess.run(["git", "archive", "--format=tar", revision], check=True, cwd=ROOT, stdout=stream)
        stream.seek(0)
        with open_tar(fileobj=stream) as archive:
            archive.extractall(source, filter="data")
    return f"path:{source}"


def nix_base(work, revision):
    """Loads the Nix image of this checkout's server, or of [revision]'s, and returns its reference."""
    link = work / "base"
    subprocess.run(["nix", "build", "--out-link", link, f"{flake(work, revision)}#wordperch-image"], check=True)
    loaded = subprocess.run(["docker", "load", "--quiet", "--input", link], check=True, capture_output=True,
                            text=True).stdout
    return loaded.strip().splitlines()[-1].removeprefix("Loaded image: ")


def build(kind=None, revision=None):
    """Builds an image of the [kind] server, from [revision] if given, and returns its tag."""
    kind = kind or server_kind()
    tag = f"localhost/wordperch-test:{kind}-{uuid4().hex[:12]}"
    reader = ROOT / "apps/flutter/build/reader"
    if not (reader / "main.dart.js").is_file():
        sys.exit("Build first: tools/dev/flutter-reader")
    with TemporaryDirectory(prefix="wordperch-image-") as folder:
        work = Path(folder)
        context = work / "context"
        context.mkdir()
        shutil.copytree(reader, context / "web", symlinks=True)
        (context / "Dockerfile").write_text(LAYER.format(base=nix_base(work, revision)))
        subprocess.run(["docker", "build", "--pull=false", "--quiet", "--tag", tag, context], check=True,
                       stdout=subprocess.DEVNULL, env=dict(os.environ, DOCKER_BUILDKIT="1"))
    return tag


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--revision", help="build the server this commit built instead of this checkout's")
    arg = parser.parse_args()
    print(build(revision=arg.revision))
