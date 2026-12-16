"""Build an exported revision without Compose. Never modify a checkout or a running installation."""
import argparse
import json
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
        subprocess.run(["git", "archive", "--format=tar", revision, "--", ".",
                        *(":(exclude)" + entry for entry in REMOVED)],
                       cwd=ROOT, check=True, stdout=archive)
        archive.seek(0)
        with open_tar(fileobj=archive) as files:
            files.extractall(directory, filter="data")
    if any((directory / entry).exists() for entry in REMOVED):
        raise AssertionError("The exported tree still contains a Kotlin UI module")
    if (ROOT / ".android-sdk").is_dir():
        (directory / ".android-sdk").symlink_to((ROOT / ".android-sdk").resolve(), target_is_directory=True)

    # Release Please updates the old XcodeGen project only while it ships.
    # In the export, drop precisely that entry and verify every remaining path.
    path = directory / ".github/release-please-config.json"
    config = json.loads(path.read_text())
    package = config["packages"]["."]
    if "extra-files" in package:
        legacy = {"type": "generic", "path": "apps/ios/project.yml"}
        package["extra-files"] = [item for item in package["extra-files"] if item != legacy]
        if not package["extra-files"]:
            del package["extra-files"]
        path.write_text(json.dumps(config, indent=2) + "\n")

    # The Docker build uses the same serverOnly graph with unmodified settings.
    # Additionally prove that a later deletion of unused Compose plugins is safe.
    for name in ("build.gradle.kts", "build-logic/build.gradle.kts", "gradle/libs.versions.toml"):
        file = directory / name
        file.write_text("".join(line for line in file.read_text().splitlines(keepends=True)
                                if "compose" not in line.lower()))


def verify_web(directory):
    # Exercise the release checks themselves using the exported source, never
    # the operator's configuration or the live reading installation.
    path = str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    with TemporaryDirectory() as home, patch.dict(os.environ, WORDPERCH_HOME=home, PATH=path):
        preflight = runpy.run_path(str(directory / "tools/release/household"))
        preflight["verify_browser_startup"](directory, flutter=True)


def verify_staging(directory):
    """Rehearse packaging with a disposable Android identity and no installed reader."""
    export(directory)
    path = str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    with TemporaryDirectory() as home, patch.dict(os.environ, WORDPERCH_HOME=home, PATH=path):
        root = Path(home)
        release = runpy.run_path(str(directory / "tools/release/household"))
        if release["HOME"] != root.resolve() or not release["flutter_source"](directory):
            raise AssertionError("Expected a disposable release folder and Flutter export")
        tools = directory / ".android-sdk/libexec/android-sdk/build-tools/36.0.0"
        key = root / ".android/debug.keystore"
        key.parent.mkdir(mode=0o700)
        (root / "releases").mkdir()
        # Only the signer and package identity are significant for the old
        # release. Its server and browser are inert stand-ins.
        for name in ("server/bin/wordperch", "web/index.html", "web/reader.wasm", "web/wordperch.js"):
            file = root / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text("fixture")

        def run(*args, **env):
            subprocess.run(args, check=True, cwd=directory, stdin=subprocess.DEVNULL,
                           env=dict(os.environ, **env))

        run("tools/dev/flutter-native", "tv-household", WORDPERCH_BUILD_NUMBER="201")
        old = directory / "apps/flutter/build/native/tv-household/reader.apk"
        run("keytool", "-genkeypair", "-keystore", key, "-alias", "androiddebugkey",
            "-storepass:env", "ANDROID_DEBUG_PASSWORD", "-keypass:env", "ANDROID_DEBUG_PASSWORD",
            "-keyalg", "RSA", "-validity", "1", "-dname", "CN=Temporary Signing Fixture",
            ANDROID_DEBUG_PASSWORD="android")
        run(tools / "apksigner", "sign", "--ks", key, "--ks-pass", "env:ANDROID_DEBUG_PASSWORD",
            "--out", root / "base.apk", old, ANDROID_DEBUG_PASSWORD="android")
        release["stage"](201, "b" * 40, root / "server", root / "web", root / "base.apk")
        release["select"](release["release"](201))
        # Only the packaging step of the exact-revision fast path. Do not run
        # the release command, contact a device or invoke a service manager.
        with patch.object(Path, "home", return_value=root):
            release["build_candidate"](directory, 202, "c" * 40, tested=True)
        dest = release["release"](202)
        if not release["is_flutter_web"](dest / "web"):
            raise AssertionError("Missing Flutter release reader")
        apk = dest / "wordperch.apk"
        release["verify_tv_package"](tools, apk, 202)
        if release["tv_signer"](tools, apk) != release["tv_signer"](tools, root / "base.apk"):
            raise AssertionError("Signing certificate changed")
        patch_dir = release["stage_web"](202, "d" * 40, dest / "web")
        if not (patch_dir / "household/start").is_file() or release["active_build"]() != 201:
            raise AssertionError("Staging dropped the launcher or switched the active package")
        print("Disposable TV signing, package staging and browser patch passed. Build 201 stayed selected.")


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
    gradle = "tools/dev/gradlew" if Path("/etc/NIXOS").exists() else "./gradlew"
    check(gradle, "-Pwordperch.serverOnly=true", "--console=plain", ":services:server:installDist", ":services:server:distZip",
          ":plugins:open-library:jar", ":apps:connector:distZip", ":apps:connector:test", ":shared:client:desktopTest",
          ":shared:core:desktopTest", ":shared:core:wasmJsNodeTest", ":services:server:test")
    # Build the same connector launcher as a developer, including its reader
    # and native approval window. Packaging must not start an account session.
    check("tools/dev/package-personal-desktop", "--flutter", "--explain")
    launcher = directory / "apps/connector/build/personal-flutter-explain/wordperch-personal"
    window = directory / "apps/flutter/build/approval-linux/wordperch_approval"
    if not all(os.access(file, os.X_OK) for file in (launcher, window)):
        raise AssertionError("Missing Flutter account package")
    if "wordperch.connector.PassageWindowKt" not in launcher.read_text() or "apps/personal/" in launcher.read_text():
        raise AssertionError("Wrong account approval launcher")
    check("bash", "-n", launcher)
    check("tools/dev/flutter-reader", "--voice-lab")
    check("tools/dev/flutter-approval")
    check("tools/dev/flutter-native", "android")
    verify_web(directory)
    check(sys.executable, "tests/integration/flutter_install.py")
    for engine in ("chromium", "webkit", "firefox"):
        check(sys.executable, "-I", "tests/integration/queue_visibility.py", "--flutter", "--engine", engine)
    check(sys.executable, "tests/integration/flutter_reader.py")
    check(sys.executable, "tests/integration/flutter_version.py")
    check(sys.executable, "tests/integration/flutter_kavita.py")
    check(sys.executable, "tests/integration/kavita_contract.py", "--wordperch", "--flutter", "--subpath")
    print("Server, contract tests, reader and native builds passed without Compose.", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", action="store_true", help="rehearse staging with a temporary signing identity")
    options = parser.parse_args()
    with TemporaryDirectory(prefix="wordperch-retire-") as tmp:
        if options.package:
            verify_staging(Path(tmp))
        else:
            run(Path(tmp))
