"""Type-check the generated core declarations and exercise that artifact in Chromium."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread

ROOT = Path(__file__).resolve().parents[2]


def main():
    chromium = os.environ.get("CHROME_BIN") or shutil.which("chromium") or shutil.which("google-chrome")
    if chromium is None:
        raise SystemExit("Install Chromium or set CHROME_BIN.")
    generated = ROOT / "shared/core/build/compileSync/js/main/productionExecutable/kotlin"
    if not generated.is_dir():
        raise SystemExit("Build the Kotlin/JS production executable before running the browser test.")
    with TemporaryDirectory(prefix="wordperch-anchor-browser-") as directory:
        root = Path(directory)
        shutil.copytree(generated, root / "core", ignore=shutil.ignore_patterns("*.map"))
        shutil.copy(ROOT / "tests/integration/anchor_browser.mts", root)
        shutil.copy(ROOT / "fixtures/v2/reading.json", root)
        (root / "index.html").write_text(
            '<!DOCTYPE html><meta charset="utf-8"><title>WordPerch anchor vectors</title>'
            '<body data-result="pending"><script type="module" src="./anchor_browser.mjs"></script></body>',
            encoding="utf-8",
        )
        subprocess.run([
            str(ROOT / "node_modules/.bin/tsc"), "--strict", "--target", "ES2022",
            "--module", "NodeNext", "anchor_browser.mts",
        ], cwd=root, timeout=20, check=True)

        class ServerRequest(SimpleHTTPRequestHandler):
            def log_message(self, _format, *args):
                pass

        handler = partial(ServerRequest, directory=root)
        with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            worker = Thread(target=server.serve_forever)
            worker.start()
            try:
                result = subprocess.run([
                    chromium, "--headless", "--disable-gpu", "--no-first-run",
                    f"--user-data-dir={root / 'browser'}", "--virtual-time-budget=5000", "--dump-dom",
                    f"http://127.0.0.1:{server.server_port}/",
                ], capture_output=True, text=True, check=True, timeout=30)
                if 'data-result="passed"' not in result.stdout:
                    raise RuntimeError(f"Chromium did not confirm the locator vectors.\n{result.stdout}\n{result.stderr[-2500:]}")
            finally:
                server.shutdown()
                worker.join()
    print("Kotlin/JS declarations and reading vectors passed in Chromium.")


if __name__ == "__main__":
    main()
