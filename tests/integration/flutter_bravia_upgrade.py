"""Compare private TV releases in a disposable installation, never on the user's package."""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

from flutter_android_startup import prepare
from flutter_bravia import APP, PREVIEW, SDK, flutter_source, isolate, require, run
from flutter_shipping import HOUSEHOLD, gradle, shipping

VERSIONS = (200, 201, 202, 203)


def packages(directory):
    kotlin = shipping(directory)
    isolate(kotlin / "apps/android/build.gradle.kts")
    flutter = flutter_source(directory)
    unsigned = {}
    for version in (200, 202, 201, 203):
        target = directory / f"unsigned-{version}.apk"
        if version in (200, 202):
            gradle(kotlin, ":apps:android:assembleHousehold", version=version)
            source = kotlin / HOUSEHOLD
        else:
            subprocess.run(["tools/dev/flutter-native", "tv-household"], cwd=flutter, check=True,
                           env=dict(os.environ, WORDPERCH_BUILD_NUMBER=str(version)))
            source = flutter / "apps/flutter/build/native/tv-household/reader.apk"
        shutil.copyfile(source, target)
        unsigned[str(version)] = target
    prepare(directory, unsigned)
    return {version: directory / f"{version}.apk" for version in VERSIONS}


def verify_inputs(apks):
    """All four identities, versions and signatures are checked before using ADB."""
    require(tuple(apks) == VERSIONS, "Unexpected build sequence.")
    digests = {}
    signers = set()
    tools = SDK / "build-tools/36.0.0"
    for version, apk in apks.items():
        badging = run(tools / "aapt", "dump", "badging", apk)
        require(badging.startswith(f"package: name='{PREVIEW}' versionCode='{version}' ") and
                f"launchable-activity: name='{APP}.MainActivity'" in badging and
                "application-debuggable" not in badging, "Unexpected preview package or build.")
        info = run(tools / "apksigner", "verify", "--print-certs", apk)
        fingerprints = re.findall(r"certificate SHA-256 digest: ([0-9a-f]{64})", info)
        require(len(fingerprints) == 1, "Expected one signing certificate.")
        signers.add(fingerprints[0])
        digests[version] = sha256(apk.read_bytes()).hexdigest()
    require(len(signers) == 1, "Mismatched test signers.")
    return digests


class Preview:
    """Only replace or remove a package this test has installed and can identify."""

    def __init__(self, adb, apks, digests):
        self.adb = adb
        self.apks = apks
        self.digests = digests
        self.uid = None
        self.version = None

    def shell(self, *args):
        return self.adb("shell", *args)

    def present(self):
        return ("package:" + PREVIEW) in self.shell("pm", "list", "packages", "-u", PREVIEW).splitlines()

    def check(self, version):
        path = self.shell("pm", "path", PREVIEW).removeprefix("package:")
        require(re.fullmatch(r"/data/app/[a-zA-Z0-9_=./~-]+/base\.apk", path), "Unexpected preview path.")
        require(self.shell("sha256sum", path).split()[0] == self.digests[version],
                "Preview changed. Refusing to modify it.")
        details = self.shell("dumpsys", "package", PREVIEW)
        require(re.search(rf"\bversionCode={version}\b", details) and
                not re.search(r"\bDEBUGGABLE\b", details), "Unexpected installed version or debugging enabled.")
        identity = self.shell("cmd", "package", "list", "packages", "-U", PREVIEW)
        match = re.fullmatch(r"package:" + re.escape(PREVIEW) + r" uid:(\d+)", identity)
        require(match and self.uid in (None, match[1]), "Preview UID missing or changed.")
        self.uid = match[1]
        self.version = version

    def install(self, version):
        if self.version is None:
            require(version == 200 and not self.present(), "An existing preview must be preserved.")
            flag = "-R"
        else:
            require(version == self.version + 1 and version in VERSIONS, "Unexpected upgrade order.")
            self.check(self.version)
            flag = "-r"
        apk = self.apks[version]
        require(sha256(apk.read_bytes()).hexdigest() == self.digests[version], "Preview input changed.")
        result = self.adb("install", "--no-streaming", flag, apk, timeout=240)
        require("Success" in result.splitlines(), "Preview installation failed.")
        self.version = version
        self.check(version)
        print(f"Verified build {version}, package bytes and preview UID", flush=True)

    def remove(self):
        if self.version is not None:
            self.check(self.version)
            require("Success" in self.adb("uninstall", PREVIEW), "Check temporary TV preview cleanup.")
            require(not self.present(), "TV preview still present.")
            print("Verified removal of the temporary preview", flush=True)


def verify(apks, *, wake_idle=False, measure=False):
    from flutter_bravia import connect_bravia
    from flutter_bravia_navigation import idle_launcher, navigate
    fingerprints = verify_inputs(apks)
    device = Preview(connect_bravia(), apks, fingerprints)
    require("android.software.leanback" in device.shell("pm", "list", "features"), "Expected a television.")
    installed = device.shell("pm", "path", APP)
    require(installed.startswith("package:"), "Expected an installed reader, kept separate from this check.")
    free = int(device.shell("df", "-k", "/data").splitlines()[-1].split()[3]) * 1024
    require(free > 5 * max(apk.stat().st_size for apk in apks.values()), "Insufficient TV storage.")
    idle_launcher(device.shell, wake_idle)
    try:
        device.install(200)
        navigate(device.adb, PREVIEW, wake_idle, replace=device.install, measure=measure)
    finally:
        device.remove()
        require(device.shell("pm", "path", APP) == installed, "Original reader package changed.")
        print("Original reader installation path unchanged", flush=True)


def rehearse(apks, *, measure=False):
    """Exercise the same UI and transfer checks on a disposable Android TV emulator."""
    from android_emulator import emulator_app
    from flutter_bravia_navigation import navigate
    fingerprints = verify_inputs(apks)
    with TemporaryDirectory() as tmp, emulator_app(Path(tmp), tv=True, apk=apks[200]) as command:
        def adb(*args, timeout=40):
            return command(*args).decode(errors="replace").strip()

        device = Preview(adb, apks, fingerprints)
        device.check(200)
        navigate(adb, PREVIEW, False, replace=device.install, measure=measure)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--verify-upgrade", action="store_true",
                      help="exercise the isolated preview on an explicitly authorized idle BRAVIA")
    mode.add_argument("--emulator", action="store_true", help="rehearse on a new virtual TV only")
    parser.add_argument("--measure", action="store_true",
                        help="compare three more paired cold launches per client before reading")
    parser.add_argument("--wake-idle", action="store_true", help="allow waking an idle launcher")
    args = parser.parse_args()
    if args.emulator and args.wake_idle:
        parser.error("--wake-idle requires --verify-upgrade")
    with TemporaryDirectory() as tmp:
        builds = packages(Path(tmp))
        if args.emulator:
            rehearse(builds, measure=args.measure)
        else:
            verify(builds, wake_idle=args.wake_idle, measure=args.measure)
