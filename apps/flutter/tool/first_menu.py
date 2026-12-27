"""Compare how the first phone menu opens in two web builds of tool/first_menu.dart.

flutter build web --profile --wasm --no-web-resources-cdn --target=tool/first_menu.dart
python3 tool/first_menu.py before=PATH/build/web after=PATH/build/web --rounds 6
"""

import argparse
import http.server
import json
import os
import pathlib
import statistics
import subprocess
import sys
import tempfile
import threading

sys.path.append(str(pathlib.Path(__file__).resolve().parents[3] / "tools/dev"))
import silent  # noqa: E402,F401  Nothing started here can make a sound.

FRAME = """<body style="margin:0"><iframe src="/index.html"
style="border:0;width:402px;height:874px"></iframe>""".encode()


def serve(build, done):
    class Handler(http.server.SimpleHTTPRequestHandler):
        extensions_map = {
            **http.server.SimpleHTTPRequestHandler.extensions_map,
            ".wasm": "application/wasm",
            ".mjs": "text/javascript",
        }

        def __init__(self, *args):
            super().__init__(*args, directory=build)

        def end_headers(self):
            self.send_header("Cross-Origin-Opener-Policy", "same-origin")
            self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
            self.send_header("Cache-Control", "no-store")
            super().end_headers()

        def reply(self, body, kind):
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            if self.path == "/phone":
                return self.reply(FRAME, "text/html")
            super().do_GET()

        def do_POST(self):
            size = int(self.headers["Content-Length"])
            done["result"] = json.loads(self.rfile.read(size))
            self.reply(b"ok", "text/plain")
            done["event"].set()

        def log_message(self, *args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def once(build, browser, ratio=3):
    done = {"event": threading.Event()}
    server = serve(build, done)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as home:
        page = subprocess.Popen(
            [
                browser,
                "--headless=new",
                f"--user-data-dir={home}",
                "--no-first-run",
                "--window-size=900,900",
                f"--force-device-scale-factor={ratio}",
                "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
                "--use-gl=angle",
                "--use-angle=gl-egl",
                "--ignore-gpu-blocklist",
                f"http://127.0.0.1:{server.server_address[1]}/phone",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            if not done["event"].wait(120):
                raise SystemExit(f"{build} sent no result")
        finally:
            page.terminate()
            page.wait()
            server.shutdown()
    if failure := done["result"].get("failure"):
        raise SystemExit(f"{build}: {failure}")
    return done["result"]


def opening(run, index):
    start, end = run["openings"][index]
    frames = [f for f in run["phases"] if start - 1000 <= f[0] < end]
    ticks = [t for t in run["ticks"] if start <= t[0] <= start + 790000]
    gaps = [(b[0] - a[0]) / 1000 for a, b in zip(ticks, ticks[1:]) if a[1]]
    return {
        "build": max((f[2] - f[1]) / 1000 for f in frames),
        "draw": max((f[4] - f[3]) / 1000 for f in frames),
        "third": (frames[2][4] - frames[2][3]) / 1000,
        "late": sum(gap > 25 for gap in gaps),
    }


def early(run):
    until = run["started"] + 5_000_000
    return max((f[4] - f[3]) / 1000 for f in run["phases"] if f[0] < until)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("builds", nargs="+", metavar="NAME=BUILD")
    parser.add_argument("--rounds", type=int, default=6)
    parser.add_argument("--browser", default="chromium")
    parser.add_argument("--ratio", type=float, default=3)
    parser.add_argument("--keep", type=pathlib.Path)
    options = parser.parse_args()
    builds = dict(entry.split("=", 1) for entry in options.builds)
    runs = {name: [] for name in builds}
    for turn in range(options.rounds):
        for name, build in builds.items():
            run = once(build, options.browser, options.ratio)
            runs[name].append(run)
            if options.keep:
                options.keep.mkdir(parents=True, exist_ok=True)
                kept = options.keep / f"{name}-{turn + 1}.json"
                kept.write_text(json.dumps(run))
            first = opening(run, 0)
            print(
                f"{name:8} {turn + 1} load {os.getloadavg()[0]:3.0f}"
                f" | on screen {run['first']:5.0f} ready {run['ready']:5.0f} ms"
                f" | slowest drawing before the menu {early(run):4.0f}"
                f" | first menu: draw {first['draw']:4.0f}"
                f" (frame 3 {first['third']:4.0f}) build {first['build']:3.0f}"
                f" late {first['late']}",
                flush=True,
            )
    for name, all_runs in runs.items():
        later = [opening(r, i) for r in all_runs for i in range(1, 20)]
        first = [opening(r, 0) for r in all_runs]
        middle = statistics.median
        print(
            f"\n{name}: {all_runs[0]['browser']}, wasm {all_runs[0]['wasm']}\n"
            f"  medians: on screen {middle(r['first'] for r in all_runs):.0f} ms,"
            f" ready {middle(r['ready'] for r in all_runs):.0f} ms\n"
            f"  first menu: draw {middle(f['draw'] for f in first):.0f} ms,"
            f" late {statistics.mean(f['late'] for f in first):.2f}\n"
            f"  later menus: draw {middle(f['draw'] for f in later):.0f} ms,"
            f" late {statistics.mean(f['late'] for f in later):.2f}"
        )


if __name__ == "__main__":
    main()
