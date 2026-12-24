"""Time and picture the web glass lab in a browser nothing can drive from outside, such as Safari.

    python3 -I tool/web_glass_page.py OUT 'open -a Safari URL' QUERY...
    python3 -I tool/web_glass_page.py OUT 'firefox --profile DIR --kiosk URL' QUERY...

It needs only Python. It starts the browser on its own page, which loads each query in a phone sized frame and sends
back what it measured. WEB_GLASS_FILES names the lab's build, and WEB_GLASS_READER a reader build to load last, to
see which engine the reader picks. WEB_GLASS_CLOSE names a program to close afterwards if it wasn't running before.
"""
import base64
import json
import os
import shlex
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import web_glass_server as lab  # noqa: E402

OUT = Path(sys.argv[1])
OPEN = sys.argv[2]
ASKED = sys.argv[3:]
READER = Path(os.environ.get("WEB_GLASS_READER") or "/nowhere")
CLOSE = os.environ.get("WEB_GLASS_CLOSE")
DONE = threading.Event()
FADE = """<script>
const put = CSSStyleDeclaration.prototype.setProperty;
CSSStyleDeclaration.prototype.setProperty = function(name, value, ...rest) {
  return put.call(this, name, String(value).includes('safe-area-inset-top') ? '62px' : value, ...rest);
};
</script>"""
PAGE = """<!doctype html><meta charset=utf-8><title>Web glass</title><meta name=viewport content='width=device-width,initial-scale=1'><body style="margin:0;background:#333"><script>
const asked = %s, wait = ms => new Promise(r => setTimeout(r, ms));
const send = data => fetch('/report', {method: 'POST', body: JSON.stringify(data)});
const card = () => { const g = document.createElement('canvas').getContext('webgl2'); if (!g) return 'none';
  const e = g.getExtension('WEBGL_debug_renderer_info'); return g.getParameter(e ? e.UNMASKED_RENDERER_WEBGL : g.RENDERER); };
const canvases = root => [...root.querySelectorAll('*')].flatMap(n => [...(n.tagName === 'CANVAS' ? [n] : []), ...(n.shadowRoot ? canvases(n.shadowRoot) : [])]);
async function one(src, name) {
  const f = document.createElement('iframe'); f.style = 'border:0;width:402px;height:874px'; f.src = src; document.body.replaceChildren(f);
  const out = {name, lines: [], errors: []}, from = performance.now(); let seen = false;
  while (performance.now() - from < 45000) {
    const w = f.contentWindow;
    if (w && !w.heard && w.location.href !== 'about:blank') { w.heard = true; const log = w.console.log;
      w.console.log = (...a) => { out.lines.push(String(a[0])); log.apply(w.console, a); };
      w.addEventListener('error', e => out.errors.push(e.message)); }
    if (out.lines.some(l => l.startsWith('LAB '))) break;
    if (!src.includes('speed=') && performance.now() - from > 11000) break;
    await wait(100);
  }
  const w = f.contentWindow;
  out.files = w.performance.getEntriesByType('resource').map(r => r.name.split('/').pop()).filter(n => /wasm|canvaskit|main\\.dart/.test(n));
  out.ratio = w.devicePixelRatio; out.isolated = w.crossOriginIsolated;
  try { const all = canvases(w.document).filter(c => c.width > 300); out.canvases = all.map(c => [c.width, c.height]);
    if (all.length && !src.includes('speed=')) { const flat = document.createElement('canvas'); flat.width = all[0].width; flat.height = all[0].height;
      await new Promise(r => w.requestAnimationFrame(r)); for (const c of all) flat.getContext('2d').drawImage(c, 0, 0); out.picture = flat.toDataURL('image/png'); } }
  catch (e) { out.errors.push('picture: ' + e); }
  await send(out);
}
(async () => { await send({name: 'browser', agent: navigator.userAgent, card: card(), ratio: devicePixelRatio, visible: document.visibilityState});
  for (const q of asked) await one('/?' + q, q);
  if (%s) await one('/reader/', 'whole reader'); document.body.textContent = 'Done.'; await send({name: 'done'}); })();
</script>"""


class Handler(lab.Files):
    def do_GET(self):
        if self.path.startswith("/?") and "fade=1" in self.path:
            page = (lab.WEB / "index.html").read_text().replace(
                "initial-scale=1", "initial-scale=1,viewport-fit=cover", 1).replace("<head>", "<head>" + FADE, 1)
            return self.reply("text/html", page.encode())
        if self.path == "/run":
            return self.reply("text/html", (PAGE % (json.dumps(ASKED), json.dumps(READER.is_dir()))).encode())
        if self.path.split("?")[0].startswith("/reader/"):
            name = self.path.split("?")[0].removeprefix("/reader/") or "index.html"
            file = (READER / name).resolve()
            if READER.resolve() in file.parents and file.is_file():
                return self.reply(self.guess_type(str(file)), file.read_bytes())
            return self.send_error(404)
        return super().do_GET()

    def do_POST(self):
        said = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        picture = said.pop("picture", None)
        if picture:
            name = "".join(c if c.isalnum() else "-" for c in said["name"])
            (OUT / f"{name}.png").write_bytes(base64.b64decode(picture.split(",", 1)[1]))
        print(json.dumps(said), flush=True)
        self.reply("text/plain", b"ok")
        if said["name"] == "done":
            DONE.set()

    def reply(self, kind, data):
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def running():
    found = subprocess.run(["pgrep", "-x", CLOSE], check=False, capture_output=True, text=True) if CLOSE else None
    return set(found.stdout.split()) if found else set()


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    before = running()
    awake = subprocess.Popen(["caffeinate", "-d", "-u", "-t", "900"]) if sys.platform == "darwin" else None
    url = f"http://localhost:{lab.serve(False, Handler)}/run"
    browser = subprocess.Popen([part.replace("URL", url) for part in shlex.split(OPEN)], start_new_session=True)
    finished = DONE.wait(50 * (len(ASKED) + 1))
    time.sleep(1)
    if browser.poll() is None:
        os.killpg(browser.pid, signal.SIGTERM)
    for started in running() - before if not before else ():
        os.kill(int(started), signal.SIGTERM)
    if awake:
        awake.terminate()
    print(json.dumps({"finished": finished, "was_open": bool(before)}))


if __name__ == "__main__":
    main()
