"""Build the archived Kotlin server in a disposable directory, long after its sources left this tree (#270, M10 S9).

    python3 -I tests/integration/kotlin_server_archive.py     # builds it once, then prints bin/wordperch

The Kotlin server was retired once the Rust server served alone (Preview 216). KOTLIN_SERVER is the last main commit
where it built, the Kotlin-vs-Rust comparison showed 0 differences and the main gate passed. Its sources stay at
https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server.

Like flutter_shipping.py, this never builds from mutable checkout files: it `git archive`s that commit and runs
`:services:server:distZip` and the plugin fixtures' JARs (plugins/testing) with that revision's own Gradle wrapper. The
result is cached per commit in WORDPERCH_KOTLIN_ARCHIVE, by default /storage/wordperch-rust/kotlin-server where that
folder exists, else ~/.cache/wordperch/kotlin-server:

    <cache>/<commit>/wordperch-<version>.zip   the distribution
    <cache>/<commit>/wordperch/bin/wordperch   that distribution unpacked
    <cache>/<commit>/plugins/<name>.jar        the plugin fixtures the archived server loads

It runs with a JDK 17 on the path (on NixOS: `nix shell nixpkgs#jdk17 -c ...`). Its users: kotlin_reopen.py (Kotlin's
Flyway reopens what Rust migrated), `tools/dev/rust-gate compare-kotlin` (the conformance comparison against it),
database_backup.py and writes_since.py (backups crossed both ways) and any check run with WORDPERCH_TEST_SERVER=kotlin.
"""
from contextlib import contextmanager
import fcntl
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tarfile import open as open_tar
from tempfile import TemporaryDirectory, TemporaryFile
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
KOTLIN_SERVER = "337dcb69a751f28594397e3bdcaa7b81f43d4de7"
# The plugin fixtures the Kotlin server loads as JARs; the Rust server's are their WebAssembly twins in plugins/fixtures.
PLUGIN_JARS = ("greeter-v1", "greeter-v2", "broken", "hook-recorder", "view-lab", "boundary-lab")


def cache_root():
    if configured := os.environ.get("WORDPERCH_KOTLIN_ARCHIVE"):
        return Path(configured)
    storage = Path("/storage/wordperch-rust")
    if storage.is_dir() and os.access(storage, os.W_OK):
        return storage / "kotlin-server"
    return Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "wordperch/kotlin-server"


def folder():
    """The archive build's folder, built first if it isn't there yet."""
    done = cache_root() / KOTLIN_SERVER
    if (done / "wordperch/bin/wordperch").is_file():
        return done
    done.parent.mkdir(parents=True, exist_ok=True)
    with locked(done.parent / f".{KOTLIN_SERVER}.lock"):
        if not (done / "wordperch/bin/wordperch").is_file():
            build(done)
    return done


def executable():
    """The archived Kotlin server's bin/wordperch."""
    return folder() / "wordperch/bin/wordperch"


def install():
    """The archived Kotlin server's unpacked distribution (bin/ and lib/)."""
    return folder() / "wordperch"


def plugin_jar(name):
    """The archived build of plugin fixture [name]'s JAR, or None for a fixture Kotlin never had."""
    jar = folder() / "plugins" / f"{name}.jar"
    return jar if jar.is_file() else None


@contextmanager
def locked(path):
    with open(path, "a") as handle:
        fcntl.lockf(handle, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.lockf(handle, fcntl.LOCK_UN)


def source(directory):
    """The archived commit's tree in [directory], from Git's objects, never from this checkout's files."""
    if subprocess.run(["git", "cat-file", "-e", KOTLIN_SERVER + "^{commit}"], cwd=ROOT).returncode:
        sys.exit(f"The archived Kotlin server's commit {KOTLIN_SERVER[:8]} is missing: fetch origin first.")
    with TemporaryFile() as stream:
        subprocess.run(["git", "archive", "--format=tar", KOTLIN_SERVER], check=True, cwd=ROOT, stdout=stream)
        stream.seek(0)
        with open_tar(fileobj=stream) as archive:
            archive.extractall(directory, filter="data")
    if (ROOT / ".android-sdk").is_dir():
        (directory / ".android-sdk").symlink_to((ROOT / ".android-sdk").resolve(), target_is_directory=True)
    return directory


def build(done):
    """Builds the distribution and the fixture JARs at KOTLIN_SERVER and moves them to [done] in one rename."""
    with TemporaryDirectory(prefix=".build-", dir=done.parent) as tmp:
        work = source(Path(tmp) / "source")
        wrapper = "tools/dev/gradlew" if Path("/etc/NIXOS").exists() else "./gradlew"
        jars = [f":plugins:testing:{name}:jar" for name in PLUGIN_JARS]
        print(f"Building the archived Kotlin server at {KOTLIN_SERVER[:8]} (several minutes, once)", file=sys.stderr,
              flush=True)
        subprocess.run([wrapper, "--no-daemon", "--console=plain", "--quiet", ":services:server:distZip", *jars],
                       cwd=work, check=True, stdout=sys.stderr)
        staged = Path(tmp) / "staged"
        (staged / "plugins").mkdir(parents=True)
        (distribution,) = (work / "services/server/build/distributions").glob("wordperch*.zip")
        shutil.copy2(distribution, staged / distribution.name)
        with ZipFile(distribution) as archive:
            archive.extractall(staged / "unpacked")
        (unpacked,) = (staged / "unpacked").iterdir()
        unpacked.rename(staged / "wordperch")
        (staged / "unpacked").rmdir()
        for script in (staged / "wordperch/bin").iterdir():
            script.chmod(0o755)
        for name in PLUGIN_JARS:
            shutil.copy2(work / f"plugins/testing/{name}/build/libs/{name}.jar", staged / "plugins" / f"{name}.jar")
        staged.rename(done)


if __name__ == "__main__":
    print(executable())
