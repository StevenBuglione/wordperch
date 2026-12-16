"""Install-only TV compatibility check. Use with the bravia lock and explicit authorization.

No wake, UI launch, microphone use, account, pairing, household URL or media.
Never update or uninstall an existing package, even a previous preview.
"""
import argparse
from hashlib import sha256
from pathlib import Path
import re
import subprocess
import zipfile

APP = "com.wordperch.app"
PREVIEW = APP + ".preview"
BUILD = Path(__file__).resolve().parents[2] / "apps/flutter/build"
APK = BUILD / "native/tv-preview/reader.apk"
SDK = BUILD / "android-sdk/libexec/android-sdk"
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


def verify():
    badging = run(SDK / "build-tools/36.0.0/aapt", "dump", "badging", APK)
    require(badging.startswith("package: name='" + PREVIEW + "' "), "Expected an isolated Flutter preview.")
    require("launchable-activity: name='" + APP + ".MainActivity'" in badging, "TV entry missing.")
    digest = sha256(APK.read_bytes()).hexdigest()
    devices = [line.split()[0] for line in run(ADB, "devices", "-l").splitlines()
               if "bravia" in line.lower() and " device " in line]
    require(len(devices) == 1, "Expected one connected BRAVIA.")
    serial = devices[0]

    def adb(*args, timeout=25):
        return run(ADB, "-s", serial, *args, timeout=timeout)

    def shell(*args):
        return adb("shell", *args)

    def preview_present():
        return "package:" + PREVIEW in shell("pm", "list", "packages", "-u", PREVIEW).splitlines()

    require("android.software.leanback" in shell("pm", "list", "features"), "Not a TV.")
    abi = shell("getprop", "ro.product.cpu.abi")
    with zipfile.ZipFile(APK) as package:
        require("lib/" + abi + "/libflutter.so" in package.namelist(), "Missing Flutter engine for TV ABI.")
    installed = shell("pm", "path", APP)
    require(installed.startswith("package:"), "Expected the original reader on this device.")
    require(not preview_present(), "An existing preview must be preserved.")
    require(int(shell("df", "-k", "/data").splitlines()[-1].split()[3]) * 1024 > APK.stat().st_size * 4,
            "Insufficient TV space for temporary preview.")
    # The Android 12 package help command prints its manual and exits 255.
    help_text = run(ADB, "-s", serial, "shell", "cmd", "package", "help", accepted=(0, 255))
    require("-R: disallow replacement" in help_text, "TV cannot prevent replacement.")
    result = adb("install", "--no-streaming", "-R", APK, timeout=240)
    require("Success" in result.splitlines(), "TV declined the isolated preview.")
    try:
        path = shell("pm", "path", PREVIEW).removeprefix("package:")
        require(re.fullmatch(r"/data/app/[a-zA-Z0-9_=./~-]+/base\.apk", path), "Unexpected preview path.")
        require(shell("sha256sum", path).split()[0] == digest, "Installed APK did not match preview.")
        details = shell("dumpsys", "package", PREVIEW)
        require("primaryCpuAbi=" + abi in details, "Preview did not select the native TV ABI.")
        require("android.intent.category.LEANBACK_LAUNCHER" in details, "TV launcher not registered.")
        print("Verified isolated TV install, APK hash, engine ABI and launcher", abi, flush=True)
    finally:
        require("Success" in adb("uninstall", PREVIEW), "Check temporary TV preview cleanup.")
        require(not preview_present(), "TV preview still present.")
        require(shell("pm", "path", APP) == installed, "Original reader package changed.")
        print("Temporary preview removed, original reader path unchanged", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify-install", action="store_true", required=True)
    parser.parse_args()
    verify()
