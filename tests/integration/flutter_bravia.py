"""TV compatibility check, install-only by default. Use with the bravia lock and explicit authorization.

Navigation and waking an idle TV require separate explicit flags. No personal data or media.
Never update or uninstall an existing package, even a previous preview.
"""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import re
import subprocess
from tarfile import open as open_tar
from tempfile import TemporaryDirectory, TemporaryFile
import zipfile

APP = "com.wordperch.app"
PREVIEW = APP + ".preview"
BUILD = Path(__file__).resolve().parents[2] / "apps/flutter/build"
APK = BUILD / "native/tv-preview/reader.apk"
SDK = BUILD / "android-sdk/libexec/android-sdk"
if not SDK.is_dir():
    SDK = Path(os.environ.get("ANDROID_HOME", BUILD.parents[2] / ".android-sdk/libexec/android-sdk"))
ADB = SDK / "platform-tools/adb"


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def run(*args, timeout=25, accepted=(0,)):
    try:
        proc = subprocess.run(args, timeout=timeout, capture_output=True)
    except (OSError, subprocess.TimeoutExpired):
        raise SystemExit("TV tool unavailable or timed out. Check preview status.") from None
    require(proc.returncode in accepted, "TV command failed. Check preview status.")
    return proc.stdout.decode(errors="replace").strip()


def isolate(target):
    config = target.read_text()
    original = f'applicationId = "{APP}"'
    require(config.count(original) == 1, "Unexpected application ID declaration.")
    target.write_text(config.replace(original, f'applicationId = "{PREVIEW}"'))


def export(directory):
    """Extract the committed tree at HEAD, never the mutable checkout or its build output."""
    root = Path(__file__).resolve().parents[2]
    with TemporaryFile() as archive:
        subprocess.run(["git", "archive", "--format=tar", "HEAD"], cwd=root, check=True, stdout=archive)
        archive.seek(0)
        with open_tar(fileobj=archive) as files:
            files.extractall(directory, filter="data")
    if (root / ".android-sdk").is_dir():
        (directory / ".android-sdk").symlink_to((root / ".android-sdk").resolve(), target_is_directory=True)


def flutter_source(directory):
    source = directory / "src"
    source.mkdir()
    export(source)
    isolate(source / "apps/flutter/android/app/build.gradle.kts")
    return source


def release_preview(directory):
    """Build the private release in a throwaway export under the preview ID."""
    from flutter_android_startup import prepare
    source = flutter_source(directory)
    subprocess.run(["tools/dev/flutter-native", "tv-household"], check=True, cwd=source,
                   env=dict(os.environ, WORDPERCH_BUILD_NUMBER="201"))
    unsigned = source / "apps/flutter/build/native/tv-household/reader.apk"
    prepare(directory, {"preview": unsigned})
    return directory / "preview.apk"


def connect_bravia():
    devices = [line.split()[0] for line in run(ADB, "devices", "-l").splitlines()
               if "bravia" in line.lower() and " device " in line]
    require(len(devices) == 1, "Expected one connected BRAVIA.")
    serial = devices[0]

    # Reject a TV without Package Manager's explicit no-replacement option.
    help_text = run(ADB, "-s", serial, "shell", "cmd", "package", "help", accepted=(0, 255))
    require("-R: disallow replacement" in help_text, "TV cannot prevent replacement.")

    def adb(*args, timeout=25):
        return run(ADB, "-s", serial, *args, timeout=timeout)

    return adb


def verify(apk=APK, *, release=False, navigation=False, wake_idle=False):
    badging = run(SDK / "build-tools/36.0.0/aapt", "dump", "badging", apk)
    require(badging.startswith("package: name='" + PREVIEW + "' "), "Expected an isolated Flutter preview.")
    require("launchable-activity: name='" + APP + ".MainActivity'" in badging, "TV entry missing.")
    if release:
        require("application-debuggable" not in badging and "versionCode='201'" in badging,
                "Expected a release preview at build 201.")
        run(SDK / "build-tools/36.0.0/apksigner", "verify", apk)
    digest = sha256(apk.read_bytes()).hexdigest()
    adb = connect_bravia()

    def shell(*args):
        return adb("shell", *args)

    def preview_present():
        return "package:" + PREVIEW in shell("pm", "list", "packages", "-u", PREVIEW).splitlines()

    require("android.software.leanback" in shell("pm", "list", "features"), "Not a TV.")
    abi = shell("getprop", "ro.product.cpu.abi")
    with zipfile.ZipFile(apk) as package:
        require("lib/" + abi + "/libflutter.so" in package.namelist(), "Missing Flutter engine for TV ABI.")
    installed = shell("pm", "path", APP)
    require(installed.startswith("package:"), "Expected the original reader on this device.")
    require(not preview_present(), "An existing preview must be preserved.")
    require(int(shell("df", "-k", "/data").splitlines()[-1].split()[3]) * 1024 > apk.stat().st_size * 4,
            "Insufficient TV space for temporary preview.")
    result = adb("install", "--no-streaming", "-R", apk, timeout=240)
    require("Success" in result.splitlines(), "TV declined the isolated preview.")
    try:
        path = shell("pm", "path", PREVIEW).removeprefix("package:")
        require(re.fullmatch(r"/data/app/[a-zA-Z0-9_=./~-]+/base\.apk", path), "Unexpected preview path.")
        require(shell("sha256sum", path).split()[0] == digest, "Installed APK did not match preview.")
        details = shell("dumpsys", "package", PREVIEW)
        require("primaryCpuAbi=" + abi in details, "Preview did not select the native TV ABI.")
        require("android.intent.category.LEANBACK_LAUNCHER" in details, "TV launcher not registered.")
        print("Verified isolated TV install, APK hash, engine ABI and launcher", abi, flush=True)
        if navigation:
            from flutter_bravia_navigation import navigate
            navigate(adb, PREVIEW, wake_idle)
    finally:
        require("Success" in adb("uninstall", PREVIEW), "Check temporary TV preview cleanup.")
        require(not preview_present(), "TV preview still present.")
        require(shell("pm", "path", APP) == installed, "Original reader package changed.")
        print("Temporary preview removed, original reader path unchanged", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify-install", action="store_true", required=True)
    parser.add_argument("--release-preview", action="store_true",
                        help="build a release-mode preview with an isolated ID and disposable signing identity")
    parser.add_argument("--verify-navigation", action="store_true")
    parser.add_argument("--wake-idle", action="store_true")
    args = parser.parse_args()
    if args.wake_idle and not args.verify_navigation:
        parser.error("--wake-idle requires --verify-navigation")
    if args.release_preview:
        with TemporaryDirectory() as tmp:
            verify(release_preview(Path(tmp)), release=True, navigation=args.verify_navigation,
                   wake_idle=args.wake_idle)
    else:
        verify(navigation=args.verify_navigation, wake_idle=args.wake_idle)
