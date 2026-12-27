"""Runs on the signing Mac over SSH. Use the household command on the release host."""
from datetime import datetime, timezone
import json
import os
import time
from pathlib import Path
import plistlib
import re
import subprocess
import tempfile


class DeviceError(RuntimeError):
    """A diagnostic safe to show on the release host."""


def require(ok, message):
    if not ok:
        raise DeviceError(message)


def device(*args, retry=True):
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "result.json"
        result = subprocess.run(["xcrun", "devicectl", *args, "--json-output", str(path), "--timeout", "90"],
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=105)
        if result.returncode == 0:
            return json.loads(path.read_text())["result"]
    locked = re.search(rb"\blocked\b", result.stdout + result.stderr, re.I)
    # CoreDevice can lose its connection between listing the phone and reading
    # the installed build. Only retry that read, never an install or a locked phone.
    if retry and not locked and args[:3] == ("device", "info", "apps"):
        time.sleep(2)
        return device(*args, retry=False)
    reason = "Unlock the iPhone." if locked else "Check pairing, reachability and Developer Mode."
    raise DeviceError("iPhone " + " ".join(args[:3]) + " failed. " + reason)


def verify_reader_binary(app, info):
    """Defense in depth for both a new archive and a phone-only retry using a cached archive."""
    require(info.get("CFBundleSupportedPlatforms") == ["iPhoneOS"] and
            info.get("CFBundleExecutable") == "WordPerch", "Expected a WordPerch device build")
    require(not (app / "WordPerch.debug.dylib").exists(), "Refusing a debug reader")
    require((app / "WordPerch").stat().st_size > 0, "Empty WordPerch executable")


class Expired(DeviceError):
    """The profile inside an archive ran out after it was signed, or before."""


def signed_profile(app):
    return plistlib.loads(subprocess.check_output(
        ["security", "cms", "-D", "-i", str(app / "embedded.mobileprovision")], stderr=subprocess.DEVNULL))


def runs_out(profile):
    return profile["ExpirationDate"].replace(tzinfo=timezone.utc)


def verify_app(app, number, version, config):
    check = subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], capture_output=True)
    require(check.returncode == 0, "Invalid archive signature")
    info = plistlib.loads((app / "Info.plist").read_bytes())
    require(info["CFBundleIdentifier"] == "com.wordperch.app" and info["CFBundleVersion"] == str(number)
            and info["CFBundleShortVersionString"] == version, "Archive identity or version mismatch")
    verify_reader_binary(app, info)
    signed = plistlib.loads(subprocess.check_output(
        ["codesign", "-d", "--entitlements", ":-", str(app)], stderr=subprocess.DEVNULL))
    team = config["team"]
    require(signed.get("com.apple.developer.team-identifier") == team and
            signed.get("application-identifier") == team + ".com.wordperch.app", "Signing identity changed")
    profile = signed_profile(app)
    if runs_out(profile) <= datetime.now(timezone.utc):
        raise Expired("Expired iPhone provisioning profile. Renew it in Xcode on the Mac, then run the same command again.")
    require(team in profile["TeamIdentifier"] and config["udid"] in profile["ProvisionedDevices"],
            "The selected iPhone is outside the signed profile")


def paired_phone(udid):
    matches = [d for d in device("list", "devices")["devices"]
               if d["hardwareProperties"].get("udid") == udid
               and d["hardwareProperties"].get("deviceType") == "iPhone"
               and d["connectionProperties"].get("pairingState") == "paired"]
    require(len(matches) == 1, "The configured iPhone must be paired with this Mac")
    return matches[0]["identifier"]


def current(target):
    apps = device("device", "info", "apps", "--device", target, "--bundle-id", "com.wordperch.app")["apps"]
    require(len(apps) == 1 and apps[0]["bundleIdentifier"] == "com.wordperch.app",
            "Existing WordPerch installation not found.")
    return int(apps[0]["bundleVersion"]), apps[0]["version"]


def prior_build_for_update(target, number, version):
    prior, installed_version = current(target)
    require(prior <= number, "Refusing to downgrade the iPhone")
    if prior == number:
        require(installed_version == version, "The installed version does not match this build number")
        print("iPhone already on build", number)
        return None
    return prior


def install(app, number, version, udid):
    target = paired_phone(udid)
    prior = prior_build_for_update(target, number, version)
    if prior is None:
        return
    device("device", "install", "app", "--device", target, str(app))
    require(current(target) == (number, version), "Could not confirm the installed version")
    print(f"Verified iPhone update from {prior} to {number} ({version})")


def main(action, commit, number, version, config):
    if action == "current":
        if prior_build_for_update(paired_phone(config["udid"]), number, version) is not None:
            raise SystemExit(42)
        return
    if action == "status":
        installed = current(paired_phone(config["udid"]))
        print(f"iPhone has build {installed[0]} ({installed[1]})", flush=True)
        require(installed == (number, version), f"Expected server build {number} ({version}). No changes made.")
        return
    directory = Path.home() / "WordPerchReleases" / f"{commit}-{number}"
    require(not directory.is_symlink(), "Unexpected archive link")
    app = directory / "WordPerch.xcarchive/Products/Applications/WordPerch.app"
    if action == "signing":
        # Read by the Linux host, which remembers it: nothing else is printed.
        if app.is_dir():
            print(runs_out(signed_profile(app)).isoformat())
        return
    if action == "check" and not directory.exists():
        raise SystemExit(42)  # No archive yet. The Linux host may start a local signing job.
    # The serialized uploader creates only src/ before the Mac writes build.plist.
    # An interrupted transfer has no signing job to rejoin. Never run the partial copy.
    if action == "check" and all(path.name == "src" and path.is_dir() and not path.is_symlink()
                                 for path in directory.iterdir()):
        directory.rename(directory.with_name(directory.name + f".interrupted-{time.time_ns()}"))
        print("Preserved interrupted source transfer. Resending the same revision.", flush=True)
        raise SystemExit(42)
    exit_file = directory / "build.exit"
    # A dropped SSH connection does not imply the signing job has failed. Rejoin
    # only the specific job recorded by ios-archive for this revision and build.
    job = directory / "build.plist"
    if not exit_file.exists() and job.is_file() and action == "check":
        label = plistlib.loads(job.read_bytes())["Label"]
        require(label.startswith(f"com.wordperch.localarchive.{number}."), "Unexpected signing job")
        print("Checking the existing Mac signing job", number, flush=True)
        deadline = time.monotonic() + 2700
        while not exit_file.exists():
            state = subprocess.run(["launchctl", "print", f"gui/{os.getuid()}/{label}"], capture_output=True)
            if state.returncode or b"state = not running" in state.stdout:
                break
            require(time.monotonic() < deadline, "Mac is still building. Rerun update later.")
            time.sleep(3)
    if exit_file.is_file() and exit_file.read_text().strip().isdigit() and int(exit_file.read_text()) > 0 and action == "check":
        directory.rename(directory.with_name(directory.name + f".failed-{time.time_ns()}"))
        print("Preserved failed archive for diagnosis. Retrying the same revision.", flush=True)
        raise SystemExit(42)
    require(exit_file.is_file() and exit_file.read_text().strip() == "0",
            "Incomplete archive. Check archive.log and the Mac signing session before retrying.")
    try:
        verify_app(app, number, version, config)
    except Expired as expired:
        if action != "check":
            raise
        # Kept under its own number, this archive would be refused again after the profile was renewed.
        directory.rename(directory.with_name(directory.name + f".expired-{time.time_ns()}"))
        print(expired, "Signing the same revision again.", flush=True)
        raise SystemExit(42) from None
    print("Verified signed iPhone archive", number, flush=True)
    if action == "install":
        install(app, number, version, config["udid"])


def remote_main(*args):
    """Preserve the retry signal (SystemExit 42). Never echo commands or signing paths over SSH."""
    try:
        main(*args)
    except DeviceError as error:
        raise SystemExit(str(error)) from None
    except subprocess.TimeoutExpired:
        raise SystemExit("Mac device check timed out. Verify the installed build before retrying.") from None
    except Exception:
        raise SystemExit("Mac could not verify the archive or device. Check Xcode and the signing session.") from None
