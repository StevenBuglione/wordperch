"""Build an exported revision without Compose. Never modify a checkout or a running installation."""
from pathlib import Path
import subprocess
import sys
from tarfile import open as open_tar
from tempfile import TemporaryDirectory, TemporaryFile

ROOT = Path(__file__).resolve().parents[2]
REMOVED = ("ui", "apps/android", "apps/ios", "apps/web-kmp", "apps/personal",
           "build-logic/src/main/kotlin/wordperch.compose.gradle.kts")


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

    settings = directory / "settings.gradle.kts"
    content = settings.read_text()
    hosts = 'include(":apps:android", ":apps:web-kmp", ":apps:connector", ":apps:personal")'
    compose = 'include(":ui:tokens", ":ui:kit", ":ui:screens", ":ui:catalog")'
    if content.count(hosts) != 1 or content.count(compose) != 1:
        raise AssertionError("Recheck the client module list before running the rehearsal")
    settings.write_text(content.replace(hosts, 'include(":apps:connector")').replace(compose, ""))
    for name in ("build.gradle.kts", "build-logic/build.gradle.kts", "gradle/libs.versions.toml"):
        file = directory / name
        file.write_text("".join(line for line in file.read_text().splitlines(keepends=True)
                                if "compose" not in line.lower()))


def run(directory):
    export(directory)

    def check(*command):
        subprocess.run(command, cwd=directory, check=True)

    check("node", "design/brand/export.mjs", "--check")
    check("node", "tools/design/export-app-icons.mjs", "--check")
    check("node", "--test", "tests/integration/app_assets.test.mjs")
    check(sys.executable, "tools/i18n/flutter_catalog.py", "--check")
    gradle = "tools/dev/gradlew" if Path("/etc/NIXOS").exists() else "./gradlew"
    check(gradle, "--console=plain", ":services:server:installDist", ":services:server:distZip",
          ":plugins:open-library:jar", ":apps:connector:distZip", ":apps:connector:test", ":shared:client:desktopTest",
          ":shared:core:desktopTest", ":services:server:test")
    check("tools/dev/flutter-reader")
    check("tools/dev/flutter-reader", "--voice-lab")
    check("tools/dev/flutter-approval")
    check("tools/dev/flutter-native", "android")
    check("tools/dev/flutter-approval-linux")
    check(sys.executable, "-I", "tests/integration/test_dev_stack.py")
    for engine in (["--chromium"], []):
        check(sys.executable, "-I", "tests/integration/browser_startup.py", "--flutter", *engine)
    check(sys.executable, "tests/integration/flutter_install.py")
    check(sys.executable, "tests/integration/flutter_reader.py")
    check(sys.executable, "tests/integration/flutter_kavita.py")
    print("Server, contract tests, reader and native builds passed without Compose.", flush=True)


if __name__ == "__main__":
    with TemporaryDirectory(prefix="wordperch-retire-") as tmp:
        run(Path(tmp))
