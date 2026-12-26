"""Run the Flutter tests that need a browser, in Chromium: apps/flutter/test/browser.

    python3 tests/integration/flutter_browser.py

`flutter test` runs on the Dart VM and passes over a file marked @TestOn('browser') without a word. These tests guard what
only the browser's own storage can show, such as that the next reader never sees what the last one kept there.

It works in a copy of the app, so it leaves nothing in the clone it checks, and with a home of its own. It fails, and never
skips, when Flutter or Chromium is missing, when another engine answers, or when any test was skipped.
"""
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True  # The next two would leave their compiled copies in the clone.
from browser import ENGINE  # noqa: E402
from reader_javascript import browser  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
APP = "apps/flutter"
TESTS = "test/browser"
WITHIN = 600
# Build output, and the native apps, which a browser never needs.
LEFT = shutil.ignore_patterns("build", ".dart_tool", "android", "ios", "Pods")
PASSED = re.compile(r"\+([1-9]\d*): All tests passed!")


def flutter():
    """The Flutter tools/dev/flutter-review uses: the one on the path, or the pinned one in the cache."""
    cache = Path.home() / ".cache/wordperch"
    return shutil.which("flutter", path=os.pathsep.join([
        os.environ.get("PATH", ""), f"{cache}/sdk-3.50.3/flutter/bin", f"{cache}/flutter-review/sdk/bin"]))


def chromium():
    chosen = os.environ.get("CHROME_EXECUTABLE")
    return shutil.which(chosen or browser() or "")


def answered(chrome, home, env):
    """The engine that opened a page, from what it can do, and the program's version. A page is told only the first number."""
    page = Path(home) / "engine.html"
    page.write_text(f"<title></title><script>document.title = `engine=${{({ENGINE})()}}`</script>")
    done = subprocess.run([chrome, "--headless=new", "--disable-gpu", "--no-first-run", "--disable-background-networking",
                           "--disable-dev-shm-usage", f"--user-data-dir={home}/profile", "--dump-dom", page.as_uri()],
                          env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=90)
    engine = re.search(r"engine=(\w+)", done.stdout)
    said = subprocess.run([chrome, "--version"], env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=30)
    version = re.search(r"\d+(\.\d+)+", said.stdout)
    return engine[1] if engine else "nothing", version[0] if version else "of an unknown version"


def run(command, folder, env):
    done = subprocess.run(command, cwd=folder, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True, errors="replace", timeout=WITHIN)
    return done.returncode, done.stdout


def main():
    tool, chrome = flutter(), chromium()
    if not tool:
        sys.exit("flutter_browser: Flutter is missing. Put it on the path or in ~/.cache/wordperch/sdk-3.50.3/flutter.")
    if not chrome:
        sys.exit("flutter_browser: Chromium or Chrome is missing. Install it, or set CHROME_BIN to it.")
    packages = os.environ.get("PUB_CACHE", str(Path.home() / ".pub-cache"))
    kept = {name: os.environ[name] for name in ("PATH", "LANG", "TMPDIR") if name in os.environ}
    with TemporaryDirectory(prefix="wordperch-flutter-browser-", ignore_cleanup_errors=True) as home:
        env = {**kept, "HOME": home, "PUB_CACHE": packages, "CHROME_EXECUTABLE": chrome, "WORDPERCH_TEST": "1",
               "FLUTTER_SUPPRESS_ANALYTICS": "true"}
        engine, version = answered(chrome, home, env)
        print(f"browser: {engine} {version}", flush=True)
        if engine != "chromium":
            sys.exit(f"flutter_browser: asked for Chromium, but {engine} {version} answered from {chrome}.")
        app = Path(home) / "app"
        shutil.copytree(ROOT / APP, app, ignore=LEFT)
        code, output = run([tool, "--version"], app, env)
        print(output.partition("\n")[0], flush=True)
        if code == 0:
            get = [tool, "pub", "get", "--enforce-lockfile"]
            code, output = run([*get, "--offline"], app, env)
            if code != 0:
                code, output = run(get, app, env)
        if code != 0:
            sys.exit(f"{output}\nflutter_browser: Flutter couldn't get ready.")
        code, output = run([tool, "test", "--no-pub", "--platform", "chrome", "--reporter", "expanded", TESTS], app, env)
    output = "\n".join(line for line in output.splitlines() if not line.startswith("[BROWSER CONSOLE]"))
    passed = PASSED.search(output)
    if code != 0 or not passed:
        why = "a test failed" if code != 0 else "a test was skipped, or none ran"
        sys.exit(f"{output}\nflutter_browser: {why} in {APP}/{TESTS}.")
    print(f"flutter_browser: {passed[1]} tests passed")


if __name__ == "__main__":
    main()
