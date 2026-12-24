"""The web glass lab's files, with covers drawn from a number and the engine chosen by the page's address."""
import json
import os
import time
from functools import cache
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from io import BytesIO
from pathlib import Path
from random import Random
from threading import Thread
from urllib.parse import parse_qs, urlsplit

WEB = Path(os.environ.get("WEB_GLASS_FILES") or Path(__file__).resolve().parents[1] / "build/web-glass")

SMOOTH = """for (const kind of [HTMLCanvasElement, OffscreenCanvas]) {
  const get = kind.prototype.getContext;
  kind.prototype.getContext = function(type, options) {
    return get.call(this, type, type === 'webgl2' ? {...options, antialias: true} : options);
  };
}
"""


@cache
def cover(index):
    ready = WEB / f"covers/{index}.jpg"
    if ready.exists():
        return ready.read_bytes()
    from PIL import Image, ImageDraw
    dice = Random(index)
    picture = Image.new("RGB", (600, 900), tuple(dice.randrange(60, 220) for _ in range(3)))
    pen = ImageDraw.Draw(picture)
    for _ in range(12):
        x, y, r = dice.randrange(600), dice.randrange(900), dice.randrange(40, 160)
        pen.ellipse((x - r, y - r, x + r, y + r), fill=tuple(dice.randrange(256) for _ in range(3)))
    for line in range(14):
        pen.rectangle((40, 50 + line * 60, 560 - dice.randrange(260), 65 + line * 60), fill="white")
    out = BytesIO()
    picture.save(out, "JPEG", quality=88)
    return out.getvalue()


class Files(SimpleHTTPRequestHandler):
    isolated = False

    def __init__(self, *a):
        super().__init__(*a, directory=str(WEB))

    def log_message(self, *a):
        pass

    def end_headers(self):
        if self.isolated:
            self.send_header("Cross-Origin-Opener-Policy", "same-origin")
            self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_GET(self):
        if self.path.startswith("/?") and "fade=1" in self.path:
            page = (WEB / "index.html").read_text().replace(
                "initial-scale=1", "initial-scale=1,viewport-fit=cover", 1).encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(page)))
            self.end_headers()
            self.wfile.write(page)
            return
        if self.path.startswith("/cover/"):
            if "slow=1" in self.headers.get("Referer", ""):
                time.sleep(0.4 + int(self.path[7:-4]) % 6 * 0.4)
            data = cover(int(self.path[7:-4]))
            self.send_response(200)
            self.send_header("Content-Type", "image/jpeg")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        if urlsplit(self.path).path != "/flutter_bootstrap.js":
            return super().do_GET()
        text = (WEB / "flutter_bootstrap.js").read_text()
        text = text[:text.index("window.wpReport")]
        ask = parse_qs(urlsplit(self.headers.get("Referer", "")).query, keep_blank_values=True)
        config = {"canvasKitBaseUrl": "canvaskit/", "suppressMultithreadingWarning": True,
                  "wasmAllowList": {"gecko": True, "webkit": True, "blink": True}}
        if "cpu" in ask:
            config["canvasKitForceCpuOnly"] = True
        if "single" in ask:
            config["forceSingleThreadedSkwasm"] = True
        if "js" in ask:
            config["renderer"] = "canvaskit"
        if "aa" in ask:
            text = SMOOTH + text
        data = (text + "\ndocument.getElementById('launch')?.remove();"
                f"_flutter.loader.load({{config: {json.dumps(config)}}});").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/javascript")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def serve(isolated, files=Files):
    server = ThreadingHTTPServer(("localhost", 0), type("F", (files,), {"isolated": isolated}))
    Thread(target=server.serve_forever, daemon=True).start()
    return server.server_port
