"""Measure and picture the web glass prototype in real browsers.

Build lib/experiments/web_glass/main.dart into build/web-glass first.
"""
import argparse
from functools import cache
from io import BytesIO
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import subprocess
import time
from pathlib import Path
from random import Random
from threading import Thread
from urllib.parse import urlsplit, parse_qs, urlencode
from xml.etree import ElementTree

from PIL import Image, ImageDraw
from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "build/web-glass"
HOOKS = """
for (const name of ['instantiate', 'instantiateStreaming']) {
  const old = WebAssembly[name];
  WebAssembly[name] = async function(...a) {
    const out = await old.apply(this, a);
    const made = (out.instance || out).exports;
    if (made?.skwasm_getLiveObjectCounts) {
      window.engine = made;
      window.shared = Object.values(a[1] || {}).flatMap(m => Object.values(m)).find(v => v instanceof WebAssembly.Memory);
    }
    return out;
  };
}
window.alive = () => {
  const names = {17: 'image', 18: 'paint', 20: 'picture', 22: 'shader'};
  const memory = window.engine && (window.shared || Object.values(engine).find(v => v instanceof WebAssembly.Memory));
  if (!memory) return window.engine ? 'no memory ' + Object.keys(engine).filter(k => /alloc|stack/i.test(k)).join() : 'no engine';
  const at = window.place ||= engine.malloc(128);
  engine.skwasm_getLiveObjectCounts(at);
  const all = new Uint32Array(memory.buffer, at, 28);
  const out = Object.fromEntries(Object.entries(names).map(([i, n]) => [n, all[i]]));
  return out;
};
window.gl = {reads: 0, readBytes: 0, readMs: 0, uploads: 0, uploadBytes: 0, uploadMs: 0};
for (const type of [window.WebGL2RenderingContext, window.WebGLRenderingContext]) {
  if (!type) continue;
  const read = type.prototype.readPixels;
  type.prototype.readPixels = function(...a) {
    const from = performance.now();
    const out = read.apply(this, a);
    gl.reads++; gl.readBytes += a[2] * a[3] * 4; gl.readMs += performance.now() - from;
    return out;
  };
  for (const name of ['texImage2D', 'texSubImage2D']) {
    const old = type.prototype[name];
    type.prototype[name] = function(...a) {
      const pixels = a.find(v => ArrayBuffer.isView(v));
      if (pixels) { gl.uploads++; gl.uploadBytes += name === 'texImage2D' ? a[3] * a[4] * 4 : a[4] * a[5] * 4; }
      const from = performance.now();
      const out = old.apply(this, a);
      gl.uploadMs += performance.now() - from;
      return out;
    };
  }
}
"""
CARD = """() => {
  const g = document.createElement('canvas').getContext('webgl2');
  if (!g) return 'no webgl2';
  const e = g.getExtension('WEBGL_debug_renderer_info');
  return g.getParameter(e ? e.UNMASKED_RENDERER_WEBGL : g.RENDERER);
}"""


@cache
def cover(index):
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
        data = (text + "\ndocument.getElementById('launch')?.remove();"
                f"_flutter.loader.load({{config: {json.dumps(config)}}});").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/javascript")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def launch(pw, name, uncapped, window=False):
    if name == "chromium":
        args = ["--ignore-gpu-blocklist", "--enable-gpu", "--use-angle=gl-egl", "--enable-precise-memory-info", "--js-flags=--expose-gc"]
        if uncapped:
            args += ["--disable-gpu-vsync", "--disable-frame-rate-limit"]
        return pw.chromium.launch(executable_path=os.environ.get("CHROME_BIN", "/run/current-system/sw/bin/chromium"),
                                  args=args, ignore_default_args=["--disable-gpu"])
    if name == "firefox":
        prefs = {"webgl.force-enabled": True, "gfx.webrender.all": True, "webgl.disabled": False,
                 "privacy.reduceTimerPrecision": False}
        if uncapped:
            prefs["layout.frame_rate"] = 0
        return pw.firefox.launch(firefox_user_prefs=prefs, headless=not window)
    return pw.webkit.launch()


def quiet(limit, patience=300):
    until = time.time() + patience
    while os.getloadavg()[0] > limit and time.time() < until:
        time.sleep(5)
    return round(os.getloadavg()[0], 1)


def memory():
    parents, sizes = {}, {}
    for entry in Path("/proc").iterdir():
        if entry.name.isdigit():
            try:
                fields = (entry / "stat").read_text().rsplit(")", 1)[1].split()
                parents[int(entry.name)] = int(fields[1])
                sizes[int(entry.name)] = int(fields[21]) * 4096
            except OSError:
                pass
    family = {os.getpid()}
    while more := {pid for pid, up in parents.items() if up in family} - family:
        family |= more
    report = subprocess.run(["nvidia-smi", "-q", "-x"], capture_output=True, text=True).stdout
    card = 0
    for item in ElementTree.fromstring(report).iter("process_info"):
        if int(item.findtext("pid")) in family:
            card += int(item.findtext("used_memory").split()[0])
    return {"ramMB": round(sum(sizes.get(pid, 0) for pid in family) / 1e6), "gpuMB": card}


def visit(browser, port, size, ratio, ask, shot=None, wait=None):
    context = browser.new_context(viewport={"width": size[0], "height": size[1]}, device_scale_factor=ratio)
    context.add_init_script(HOOKS)
    page = context.new_page()
    lines, faults = [], []
    page.on("console", lambda m: lines.append(m.text))
    page.on("pageerror", lambda e: faults.append(str(e)))
    out = {}
    try:
        page.goto(f"http://localhost:{port}/?{urlencode(ask)}")
        page.wait_for_selector("flutter-view, flt-glass-pane", state="attached", timeout=30000)
        if shot:
            page.wait_for_timeout(6000)
            page.screenshot(path=shot)
            out = {"shot": shot}
        else:
            before = None
            samples = []
            until = int(ask.get("warm", 2)) + int(ask.get("long", 6)) + 25
            for _ in range(until * 4):
                if before is None and any("LABSTART" in x for x in lines):
                    before = page.evaluate("({...gl})")
                found = [x for x in lines if x.startswith("LAB ")]
                if found:
                    out = json.loads(found[-1][4:])
                    break
                if "watch" in ask and _ % 40 == 20:
                    if "gc" in ask:
                        page.evaluate("gc()")
                        page.wait_for_timeout(300)
                    samples.append({**memory(), "heapMB": page.evaluate(
                        "Math.round((performance.memory?.usedJSHeapSize || 0) / 1e6)"), "alive": page.evaluate("alive()")})
                page.wait_for_timeout(250)
            out["memory"] = samples
        out["card"] = page.evaluate(CARD)
        out["engine"] = page.evaluate("performance.getEntriesByType('resource').map(r => r.name.split('/').pop()).filter(n => /^(skwasm|canvaskit).*wasm/.test(n)).join()")
        out["isolated"] = page.evaluate("crossOriginIsolated")
        out["gl"] = page.evaluate("gl")
    except Exception as error:
        out["error"] = str(error)[:300]
    if faults:
        out["faults"] = faults[:3]
    other = [x for x in lines if not x.startswith("LAB")]
    if other:
        out["console"] = [x[:300] for x in other[:4]]
    context.close()
    return out


def serve(isolated):
    server = ThreadingHTTPServer(("localhost", 0), type("F", (Files,), {"isolated": isolated}))
    Thread(target=server.serve_forever, daemon=True).start()
    return server.server_port


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__)
    ask.add_argument("--browser", default="chromium")
    ask.add_argument("--size", default="402x874x3")
    ask.add_argument("--isolated", action="store_true")
    ask.add_argument("--uncapped", action="store_true")
    ask.add_argument("--window", action="store_true")
    ask.add_argument("--quiet", type=float, default=12)
    ask.add_argument("--shots")
    ask.add_argument("query", nargs="+", help="for example route=capture&speed=2500")
    a = ask.parse_args()
    wide, tall, ratio = (int(x) for x in a.size.split("x"))
    port = serve(a.isolated)
    with sync_playwright() as pw:
        browser = launch(pw, a.browser, a.uncapped, a.window)
        for query in a.query:
            values = {k: v[0] for k, v in parse_qs(query, keep_blank_values=True).items()}
            load = quiet(a.quiet)
            shot = f"{a.shots}/{a.browser}-{query.replace('&', '_').replace('=', '-')}.png" if a.shots else None
            print(json.dumps({"browser": a.browser, "query": query, "size": a.size, "load": load,
                              **visit(browser, port, (wide, tall), ratio, values, shot)}), flush=True)
        browser.close()
