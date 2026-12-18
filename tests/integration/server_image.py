"""Build a local WordPerch server image for the image checks (#270, M10 slice S7).

    python3 -I tests/integration/server_image.py                          # the Rust server (WORDPERCH_TEST_SERVER)
    python3 -I tests/integration/server_image.py --kind kotlin            # the Kotlin server alone
    python3 -I tests/integration/server_image.py --kind kotlin --revision 00275a34   # an older Kotlin build

It prints the local tag it made, for upgrade_restore.py, portable_restore.py and flutter_container.py. The base is the
Nix image (`nix build .#wordperch-image`, decision D10): the Rust server with a shell, the CA bundle and the time
zones; for `--kind kotlin`, `.#wordperch-image-kotlin`, which adds a JDK, and the Kotlin server in /opt/wordperch/kotlin
first on the path. The web reader goes in /opt/wordperch/web.

The Kotlin server is this checkout's `tools/dev/gradlew :services:server:installDist`, or for --revision one built from
that commit with its own wrapper in a disposable `git archive`, as flutter_shipping.py builds the shipping UI. The web
reader is this checkout's `tools/dev/flutter-reader` build; with --revision it is a stand-in that passes the older
server's check for a Wasm reader, since the restore checks never open it. Nothing is pulled: the base comes from Nix
and `docker build` adds files only. Images are tagged `localhost/wordperch-test:<kind>-<random>`; remove them with
`docker image rm` when done.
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
from servers import KINDS, KOTLIN_INSTALL, ROOT, server_kind  # noqa: E402

BASE = {"rust": "wordperch-image", "kotlin": "wordperch-image-kotlin"}
# Where the Dockerfile's image kept the server and reader, so the checks' paths stay as they were. The Kotlin server
# alone is `wordperch` by coming first on the path.
LAYER = """FROM {base}
COPY --chown=0:0 web /opt/wordperch/web
"""
KOTLIN_LAYER = """COPY --chown=0:0 kotlin /opt/wordperch/kotlin
ENV PATH=/opt/wordperch/kotlin/bin:/bin
"""


def nix_base(work, kind):
    """Loads the Nix image for a server of [kind] and returns its reference."""
    flake = subprocess.run([ROOT / "tools/dev/rust-flake", "source"], check=True, capture_output=True,
                           text=True).stdout.strip()
    link = work / "base"
    subprocess.run(["nix", "build", "--out-link", link, f"{flake}#{BASE[kind]}"], check=True)
    loaded = subprocess.run(["docker", "load", "--quiet", "--input", link], check=True, capture_output=True,
                            text=True).stdout
    return loaded.strip().splitlines()[-1].removeprefix("Loaded image: ")


def older_kotlin(work, revision):
    """The Kotlin server's installDist built from [revision] in a disposable copy of it."""
    source = work / "source"
    source.mkdir()
    with TemporaryFile() as stream:
        subprocess.run(["git", "archive", "--format=tar", revision], check=True, cwd=ROOT, stdout=stream)
        stream.seek(0)
        with open_tar(fileobj=stream) as archive:
            archive.extractall(source, filter="data")
    if (ROOT / ".android-sdk").is_dir():
        (source / ".android-sdk").symlink_to((ROOT / ".android-sdk").resolve(), target_is_directory=True)
    wrapper = "tools/dev/gradlew" if Path("/etc/NIXOS").exists() else "./gradlew"
    subprocess.run([wrapper, "--no-daemon", "--console=plain", "-Pwordperch.serverOnly=true",
                    ":services:server:installDist"], cwd=source, check=True)
    return source / "services/server/build/install/wordperch"


def stand_in_reader(folder):
    """A web root the Kotlin server's start-up check for a Wasm reader accepts (kotlin_reopen.py's)."""
    folder.mkdir()
    (folder / "index.html").write_text('<script src="wordperch.js"></script><!-- sw.js -->')
    (folder / "wordperch.js").write_text("// stand-in\n")
    (folder / "sw.js").write_text("// stand-in\n")
    (folder / "reader.wasm").write_bytes(b"\0asm\1\0\0\0")


def build(kind=None, revision=None):
    """Builds an image of the [kind] server and returns its tag."""
    kind = kind or server_kind()
    tag = f"localhost/wordperch-test:{kind}-{uuid4().hex[:12]}"
    with TemporaryDirectory(prefix="wordperch-image-") as folder:
        work = Path(folder)
        context = work / "context"
        context.mkdir()
        if kind == "kotlin":
            kotlin = older_kotlin(work, revision) if revision else KOTLIN_INSTALL.parents[1]
            if not (kotlin / "bin/wordperch").is_file():
                sys.exit("Build first: tools/dev/gradlew :services:server:installDist")
            shutil.copytree(kotlin, context / "kotlin", symlinks=True)
        if revision:
            stand_in_reader(context / "web")
        else:
            reader = ROOT / "apps/flutter/build/reader"
            if not (reader / "main.dart.js").is_file():
                sys.exit("Build first: tools/dev/flutter-reader")
            shutil.copytree(reader, context / "web", symlinks=True)
        layers = LAYER.format(base=nix_base(work, kind)) + (KOTLIN_LAYER if kind == "kotlin" else "")
        (context / "Dockerfile").write_text(layers)
        subprocess.run(["docker", "build", "--pull=false", "--quiet", "--tag", tag, context], check=True,
                       stdout=subprocess.DEVNULL, env=dict(os.environ, DOCKER_BUILDKIT="1"))
    return tag


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--kind", choices=KINDS, help="the server (default: WORDPERCH_TEST_SERVER, else rust)")
    parser.add_argument("--revision", help="build the Kotlin server from this commit instead of this checkout")
    arg = parser.parse_args()
    if arg.revision and (arg.kind or server_kind()) != "kotlin":
        parser.error("--revision builds an older Kotlin server: use it with --kind kotlin")
    print(build(arg.kind, arg.revision))
