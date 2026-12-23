"""Decides what an iPhone build can keep from the build before it. Called by tools/dev/flutter-stage.sh.

    hold FD FOLDER           lock an open file for the calling shell, saying so when it has to wait
    take FOLDER CHECKOUT     put the checkout's own build in FOLDER/current, starting from another checkout's if it has none
    tools FLUTTER FILE...    a fingerprint of Xcode, CocoaPods, the Flutter SDK and the given build scripts
    project APP ARG...       a fingerprint of everything `flutter build --config-only` and CocoaPods read
    ready STAGE              succeed only if the packages and project files they made are still complete

See docs/contributing/ios-builds.md.
"""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from urllib.parse import unquote, urlparse

GENERATED = {"Pods", ".symlinks", "ephemeral", "xcuserdata", "build", "Generated.xcconfig",
             "flutter_export_environment.sh"}
PARKED = 4


def fingerprint(parts):
    digest = hashlib.sha256()
    for part in parts:
        data = part if isinstance(part, bytes) else str(part).encode()
        digest.update(b"%d:" % len(data) + data)
    return digest.hexdigest()


def content(path):
    return path.read_bytes() if path.is_file() else b"missing"


def hold(fd, folder):
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print(f"Waiting for another iPhone build in {folder}", file=sys.stderr, flush=True)
        fcntl.flock(fd, fcntl.LOCK_EX)


def take(folder, checkout):
    """Every checkout builds at the same address, FOLDER/current, because compilers put it into their results. Its
    build is moved there for as long as it is the one in use, and the others wait in FOLDER/parked. A new checkout
    starts from a copy of the last one used, so it only has to build what differs."""
    folder = Path(folder)
    current, parked = folder / "current", folder / "parked"
    parked.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(folder / "copying", ignore_errors=True)
    owner = (current / "checkout").read_text() if (current / "checkout").is_file() else None
    if owner == checkout:
        return
    if owner:
        shutil.rmtree(parked / name(owner), ignore_errors=True)
        current.rename(parked / name(owner))
    else:
        shutil.rmtree(current, ignore_errors=True)
    own = parked / name(checkout)
    if own.is_dir():
        own.rename(current)
    elif owner:
        duplicate(parked / name(owner), folder / "copying")
        (folder / "copying/checkout").write_text(checkout)
        (folder / "copying").rename(current)
    else:
        current.mkdir()
        (current / "checkout").write_text(checkout)
    if owner:
        os.utime(parked / name(owner))
    waiting = sorted(parked.iterdir(), key=lambda path: path.stat().st_mtime, reverse=True)
    for index, path in enumerate(waiting):
        source = path / "checkout"
        if index >= PARKED or not source.is_file() or not Path(source.read_text()).is_dir():
            shutil.rmtree(path)


def name(checkout):
    return hashlib.sha256(checkout.encode()).hexdigest()[:16]


def duplicate(source, target):
    # On a Mac's disk the copy shares its space with the original until either changes.
    if subprocess.run(["cp", "-cpR", str(source), str(target)], capture_output=True).returncode:
        shutil.rmtree(target, ignore_errors=True)
        shutil.copytree(source, target, symlinks=True)


def tools(flutter, *scripts):
    xcode = subprocess.run(["xcode-select", "-p"], text=True, capture_output=True).stdout.strip() \
        if shutil.which("xcode-select") else ""
    cache = Path(flutter).resolve().parent / "cache"
    pod = shutil.which("pod")
    return fingerprint([xcode, content(Path(xcode).parent / "version.plist") if xcode else b"missing",
                        Path(pod).resolve() if pod else "missing", Path(flutter).resolve(),
                        content(cache / "flutter.version.json"), content(cache / "engine.stamp"),
                        *(content(Path(script)) for script in scripts)])


def project(app, *arguments):
    """Swift sources are left out: they are copied for every build, and adding one changes the Xcode project too."""
    app = Path(app)
    files = [app / "pubspec.yaml", app / "pubspec.lock"]
    files += sorted(path for path in (app / "ios").rglob("*")
                    if path.is_file() and path.suffix != ".swift"
                    and not GENERATED & set(path.relative_to(app).parts)
                    and not path.name.startswith("GeneratedPluginRegistrant."))
    return fingerprint([*arguments, *(part for path in files for part in (path.relative_to(app), content(path)))])


def ready(stage):
    stage = Path(stage)
    ios = stage / "ios"
    made = [ios / "Flutter/Generated.xcconfig", ios / "Runner/GeneratedPluginRegistrant.m", ios / "Podfile.lock",
            ios / "Pods/Manifest.lock", ios / "Pods/Pods.xcodeproj/project.pbxproj",
            ios / "Flutter/ephemeral/Packages/FlutterGeneratedPluginSwiftPackage/Package.swift"]
    if not all(path.is_file() for path in made) or content(made[2]) != content(made[3]):
        return False
    links = [*(ios / ".symlinks/plugins").glob("*"), *(ios / "Flutter/ephemeral/Packages/.packages").glob("*")]
    config = stage / ".dart_tool/package_config.json"
    try:
        roots = [package["rootUri"] for package in json.loads(config.read_text())["packages"]]
    except (OSError, ValueError, KeyError):
        return False
    folders = [Path(unquote(urlparse(root).path)) if root.startswith("file:") else config.parent / unquote(root)
               for root in roots]
    return bool(roots) and all(path.is_dir() for path in [*links, *folders])


def main(action, *rest):
    if action == "hold":
        hold(int(rest[0]), rest[1])
    elif action == "take":
        take(*rest)
    elif action == "tools":
        print(tools(*rest))
    elif action == "project":
        print(project(*rest))
    elif action == "ready":
        return 0 if ready(rest[0]) else 1
    else:
        sys.exit(__doc__)
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
