"""Build an exported revision without Compose. Never modify a checkout or a running installation."""
import argparse
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tarfile import open as open_tar
from tempfile import TemporaryDirectory, TemporaryFile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
REMOVED = ("ui", "apps/android", "apps/ios", "apps/web-kmp", "apps/personal",
           "kotlin-js-store/wasm", "build-logic/src/main/kotlin/wordperch.compose.gradle.kts")


def export(directory):
    revision = subprocess.check_output(["git", "rev-parse", "--verify", "HEAD"], cwd=ROOT, text=True).strip()
    print(f"Rehearsing retirement at {revision}", flush=True)
    with TemporaryFile() as archive:
        subprocess.run(["git", "archive", "--format=tar", revision],
                       cwd=ROOT, check=True, stdout=archive)
        archive.seek(0)
        with open_tar(fileobj=archive) as files:
            files.extractall(directory, filter="data")
    if any((directory / entry).exists() for entry in REMOVED):
        raise AssertionError("The exported tree still contains a Kotlin UI module")
    if (ROOT / ".android-sdk").is_dir():
        (directory / ".android-sdk").symlink_to((ROOT / ".android-sdk").resolve(), target_is_directory=True)


def verify_web(directory):
    # Exercise the release checks themselves using the exported source, never
    # the operator's configuration or the live reading installation.
    path = str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    with TemporaryDirectory() as home, patch.dict(os.environ, WORDPERCH_HOME=home, PATH=path):
        preflight = runpy.run_path(str(directory / "tools/release/household"))
        preflight["verify_browser_startup"](directory, flutter=True)


def run(directory):
    export(directory)

    def check(*command):
        subprocess.run(command, cwd=directory, check=True)

    check(sys.executable, "-I", "-m", "unittest", "discover", "-s", "tests/integration", "-q")
    check("node", "design/brand/export.mjs", "--check")
    check("node", "tools/design/export-app-icons.mjs", "--check")
    check("node", "--test", "tests/integration/app_assets.test.mjs")
    check(sys.executable, "-I", "tools/i18n/catalog", "check")
    check(sys.executable, "tools/i18n/flutter_catalog.py", "--check")
    check("tools/dev/flutter-native", "android")
    verify_web(directory)
    check(sys.executable, "tests/integration/flutter_install.py")
    for engine in ("chromium", "webkit", "firefox"):
        check(sys.executable, "-I", "tests/integration/queue_visibility.py", "--flutter", "--engine", engine)
    check(sys.executable, "tests/integration/flutter_reader.py")
    check(sys.executable, "tests/integration/flutter_version.py")
    check(sys.executable, "tests/integration/flutter_kavita.py")
    check(sys.executable, "tests/integration/kavita_contract.py", "--wordperch", "--subpath")
    print("Server, contract tests, reader and native builds passed without Compose.", flush=True)


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    with TemporaryDirectory(prefix="wordperch-retire-") as tmp:
        run(Path(tmp))
