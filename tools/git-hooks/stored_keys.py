"""Refuse a push that keeps something on the device under a name a phone doesn't know.

Android and iOS save only the names listed in their own code. A new name works in a browser and in every widget test,
and is refused on a phone. Two short app tests compare the lists with the source. They run here, before every push that
changes the app, so the branch that adds a name finds out itself.
"""
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
APP = "apps/flutter/"
TESTS = ("test/storage_keys_test.dart", "test/native_setting_keys_test.dart")
WATCHED = tuple(APP + path for path in ("lib/", "ios/Runner/", "android/app/src/main/", "test/support/phone_store.dart", *TESTS))


def outgoing(lines):
    """The files that the commits no remote branch has yet have changed."""
    for line in lines:
        _, tip, _, _ = line.split()
        if tip.strip("0"):
            yield from subprocess.check_output(["git", "log", "--name-only", "--format=", tip, "--not", "--remotes"],
                                               text=True).splitlines()


def sdk():
    """Git's own settings must not reach Flutter, which asks Git about its own checkout."""
    home = Path.home() / ".cache/wordperch"
    places = [home / "sdk-3.50.3/flutter/bin", home / "flutter-review/sdk/bin"]
    env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
    env["PATH"] = os.pathsep.join([*map(str, places), env.get("PATH", os.defpath)])
    env["FLUTTER_SUPPRESS_ANALYTICS"] = "true"
    return shutil.which("flutter", path=env["PATH"]), env


def check(root):
    flutter, env = sdk()
    if not flutter:
        print("stored keys: not checked, Flutter isn't installed here. The gate checks them.", file=sys.stderr)
        return 0
    app = root / APP

    def run(*args):
        return subprocess.run([flutter, *args], cwd=app, env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True)

    if not (app / ".dart_tool/package_config.json").is_file() and run("pub", "get", "--offline", "--enforce-lockfile").returncode:
        print("stored keys: not checked, the app's packages aren't here. Run tools/dev/flutter-review prepare.", file=sys.stderr)
        return 0
    ran = run("test", "--no-pub", *TESTS)
    if ran.returncode:
        print(ran.stdout + ran.stderr, file=sys.stderr)
        print("A phone refuses to save under a name it doesn't know. Run this again with\n"
              f"    cd {APP[:-1]} && flutter test {' '.join(TESTS)}", file=sys.stderr)
    return ran.returncode


def main():
    if not any(name.startswith(WATCHED) for name in outgoing(sys.stdin)):
        return 0
    return check(ROOT)


if __name__ == "__main__":
    sys.exit(main())
