"""Physical iPhone launch check using an existing development profile only.

Run on the build Mac through tools/dev/remote with both device locks. The
default performs local signing and verification without installing anything.
The temporary copy has its own bundle ID and keychain access group. No Apple
portal access, automatic registration, account login or distribution.
"""
import argparse
from datetime import datetime, timezone
from hashlib import sha1
import json
import os
import sys
from pathlib import Path
import plistlib
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps/flutter/build/native/iphone/Runner.app"
ORIGINAL = "com.wordperch.app"
PREVIEW = ORIGINAL + ".preview"
ios = runpy.run_path(str(ROOT / "tools/release/ios-device.py"))
device = ios["device"]
require = ios["require"]


def checked(*args):
    result = subprocess.run(args, capture_output=True, timeout=45)
    if result.returncode != 0:
        hints = {"errSecInternalComponent": "The signing key is unavailable in this session.",
                 "User interaction is not allowed": "The signing key needs local approval.",
                 "resource fork": "Unexpected resource fork in the copied application.",
                 "not signed at all": "Unsigned component in the application.",
                 "no identity found": "No matching signing identity."}
        detail = next((v for k, v in hints.items() if k.encode() in result.stderr), "Check the local signing session.")
        phase = "sign" if "--sign" in args else "check"
        raise ios["DeviceError"](f"{Path(args[0]).name} failed during {phase}. {detail}")
    return result.stdout


def phone():
    devices = json.loads(checked("xcrun", "xcdevice", "list", "--timeout", "6"))
    ready = [p["identifier"] for p in devices if not p.get("simulator") and p.get("available")
             and p.get("interface") == "usb" and "iPhone" in p.get("modelName", "")]
    require(len(ready) == 1, "Connect exactly one available iPhone over USB.")
    return ready[0]


def profile_for(udid):
    available = checked("security", "find-identity", "-v", "-p", "codesigning").decode()
    for directory in ("MobileDevice", "Developer/Xcode/UserData"):
        folder = Path.home() / "Library" / directory / "Provisioning Profiles"
        for path in folder.glob("*.mobileprovision"):
            profile = plistlib.loads(checked("security", "cms", "-D", "-i", path))
            entitlements = profile["Entitlements"]
            if not entitlements.get("get-task-allow") or udid not in profile.get("ProvisionedDevices", []):
                continue
            if profile["ExpirationDate"].replace(tzinfo=timezone.utc) <= datetime.now(timezone.utc):
                continue
            team = profile["TeamIdentifier"][0]
            app = entitlements["application-identifier"]
            if app not in {team + "." + suffix for suffix in ("*", "com.*", "com.wordperch.*", ORIGINAL + ".*", PREVIEW)}:
                continue
            for der in profile["DeveloperCertificates"]:
                fingerprint = sha1(der).hexdigest().upper()  # codesign identity selector
                if fingerprint in available:
                    return path, team, fingerprint
    raise ios["DeviceError"]("No existing local profile and signing identity permit the isolated iPhone preview.")


def sign_copy(folder, udid):
    path, team, identity = profile_for(udid)
    app = folder / "Preview.app"
    shutil.copytree(APP, app, symlinks=True)
    info = app / "Info.plist"
    values = plistlib.loads(info.read_bytes())
    require(values["CFBundleIdentifier"] == ORIGINAL and values["CFBundleSupportedPlatforms"] == ["iPhoneOS"],
            "Expected the original release device build.")
    require(not (app / "Runner.debug.dylib").exists(), "Debug build is not allowed.")
    for executable in [app / "Runner", app / "Frameworks/App.framework/App"]:
        require(b"wordperch/account-preview" not in executable.read_bytes(), "Unexpected account preview.")
    values.update(CFBundleIdentifier=PREVIEW, CFBundleName="WordPerch Preview", CFBundleDisplayName="WordPerch Preview")
    values.pop("CFBundleURLTypes", None)
    info.write_bytes(plistlib.dumps(values))
    shutil.copyfile(path, app / "embedded.mobileprovision")
    permissions = folder / "preview.plist"
    app_id = team + "." + PREVIEW
    permissions.write_bytes(plistlib.dumps({
        "application-identifier": app_id,
        "com.apple.developer.team-identifier": team,
        "get-task-allow": True,
        "keychain-access-groups": [app_id],
    }))
    signer = ("codesign", "--force", "--timestamp=none", "--sign", identity)
    for item in sorted((app / "Frameworks").iterdir()):
        if item.suffix in {".framework", ".dylib"}:
            checked(*signer, item)
    checked(*signer, "--entitlements", permissions, app)
    checked("codesign", "--verify", "--deep", "--strict", app)
    signed = plistlib.loads(checked("codesign", "-d", "--entitlements", ":-", app))
    require(signed["application-identifier"] == app_id and signed["keychain-access-groups"] == [app_id],
            "Preview isolation failed.")
    print("Verified existing profile, development signature and isolated preview identity", flush=True)
    return app


def verify(target, app):
    def preview():
        return device("device", "info", "apps", "--device", target, "--bundle-id", PREVIEW)["apps"]

    original = ios["current"](target)
    require(not preview(), "An existing preview must be preserved.")
    state = device("device", "info", "lockState", "--device", target)
    require(not state["passcodeRequired"], "Unlock the iPhone to run the isolated preview.")
    device("device", "install", "app", "--device", target, str(app))
    try:
        installed = preview()
        require(len(installed) == 1 and installed[0]["bundleIdentifier"] == PREVIEW,
                "Unexpected preview installation.")
        result = device("device", "process", "launch", "--device", target, PREVIEW)
        pid = result["process"]["processIdentifier"]
        time.sleep(8)
        running = device("device", "info", "processes", "--device", target)["runningProcesses"]
        require(any(p.get("processIdentifier") == pid for p in running), "Preview exited during startup.")
        print("Physical iPhone preview launched and remained running", flush=True)
    finally:
        device("device", "uninstall", "app", "--device", target, PREVIEW)
        require(not preview() and ios["current"](target) == original, "Check the preview and original installation.")
        print("Temporary preview removed, original build unchanged", flush=True)


def in_console(launch):
    """Like tools/release/ios-archive, use the existing console login for codesign."""
    require(Path("/dev/console").stat().st_uid == os.getuid(), "Sign in on the Mac first.")
    domain = f"gui/{os.getuid()}"
    label = f"com.wordperch.previewcheck.{os.getpid()}"
    with TemporaryDirectory() as folder:
        root = Path(folder)
        spec, log = root / "check.plist", root / "result.log"
        args = [sys.executable, str(Path(__file__).resolve())]
        if launch:
            args.append("--verify-launch")
        spec.write_bytes(plistlib.dumps({"Label": label, "RunAtLoad": True,
                                        "ProgramArguments": args, "WorkingDirectory": str(ROOT),
                                        "StandardOutPath": str(log), "StandardErrorPath": str(log)}))
        checked("launchctl", "bootstrap", domain, spec)
        try:
            deadline = time.monotonic() + 600
            while time.monotonic() < deadline:
                time.sleep(2)
                state = checked("launchctl", "print", f"{domain}/{label}")
                if b"state = not running" in state or b"state = exited" in state:
                    if log.exists():
                        for line in log.read_text().splitlines():
                            if line.startswith(("Verified ", "Temporary preview", "Physical iPhone",
                                                "Unlock the iPhone", "codesign failed", "No existing local")):
                                print(line)
                    require(b"last exit code = 0" in state, "Preview check did not finish successfully.")
                    return
            raise ios["DeviceError"]("Preview check timed out. Check the preview slot.")
        finally:
            checked("launchctl", "bootout", f"{domain}/{label}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify-launch", action="store_true")
    parser.add_argument("--console", action="store_true", help="Run once in the existing login session.")
    args = parser.parse_args()
    try:
        if args.console:
            in_console(args.verify_launch)
            raise SystemExit(0)
        udid = phone()
        with TemporaryDirectory() as tmp:
            signed = sign_copy(Path(tmp), udid)
            if args.verify_launch:
                verify(ios["paired_phone"](udid), signed)
    except ios["DeviceError"] as error:
        raise SystemExit(str(error)) from None
    except subprocess.TimeoutExpired:
        raise SystemExit("Device or signing check timed out. Verify preview status.") from None
