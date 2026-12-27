"""Check that the web reader still draws on an antialiased canvas in Firefox on NVIDIA (#362).

    python3 tests/integration/reader_firefox_canvas.py [apps/flutter/build/reader]

Glass copies the page out of the canvas to blur it. On NVIDIA under Linux, Firefox took 650 ms a copy until
web_reader/flutter_bootstrap.js asked for an antialiased canvas. That relies on how Flutter opens its canvas, so an
update could lose it without an error. Chromium says it is Firefox on NVIDIA here, so
any computer can check it: Flutter then takes the same path, and the page reports the canvas the reader really draws
on. It measures no speed; reader_firefox.py does, in the real Firefox.
"""
import json
import os
import subprocess
import sys
import threading
from pathlib import Path
from tempfile import TemporaryDirectory

from reader_javascript import ROOT, WITHIN, Host, Page, browser

AGENT = "Mozilla/5.0 (X11; Linux x86_64; rv:159.0) Gecko/20100101 Firefox/159.0"
REPORT = """<script>
Object.defineProperty(Navigator.prototype, 'vendor', {get: () => ''});
const ask = WebGL2RenderingContext.prototype.getParameter;
WebGL2RenderingContext.prototype.getParameter = function (name) {
  return name === this.RENDERER ? 'NVIDIA GeForce GTX 980, or similar' : ask.call(this, name);
};
for (const name of ['drawArrays', 'drawElements']) {
  for (const type of [WebGLRenderingContext, WebGL2RenderingContext]) {
    const draw = type.prototype[name], seen = new WeakSet();
    type.prototype[name] = function (...given) {
      if (!seen.has(this)) {
        seen.add(this);
        fetch('/canvas', {method: 'POST', body: JSON.stringify({
          on: this.canvas.constructor.name, by: type.name, antialias: this.getContextAttributes().antialias,
        })});
      }
      return draw.apply(this, given);
    };
  }
}
</script>"""


class Reported(Page):
    def do_GET(self):
        if self.path != "/reader/":
            return super().do_GET()
        page = (Path(self.server.reader) / "index.html").read_text().replace("<head>", "<head>" + REPORT, 1).encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(page)))
        self.end_headers()
        self.wfile.write(page)

    def do_POST(self):
        if self.path != "/canvas":
            return super().do_GET()
        said = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.send_response(204)
        self.end_headers()
        with self.server.moved:
            self.server.canvases.append(said)
            self.server.moved.notify_all()


def main():
    reader = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "apps/flutter/build/reader").resolve()
    if not (reader / "main.dart.js").is_file():
        sys.exit(f"reader_firefox_canvas: no web reader in {reader}. Build it with tools/dev/flutter-reader.")
    chrome = browser()
    if not chrome:
        sys.exit("reader_firefox_canvas: needs Chromium or Chrome. Set CHROME_BIN to it.")
    with TemporaryDirectory(prefix="wordperch-canvas-", ignore_cleanup_errors=True) as home, Host(reader) as host:
        host.RequestHandlerClass, host.canvases = Reported, []
        threading.Thread(target=host.serve_forever, daemon=True).start()
        with open(Path(home) / "browser.log", "w") as log:
            page = subprocess.Popen(
                [chrome, "--headless=new", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--no-first-run",
                 "--mute-audio", "--disable-background-networking", "--disable-component-update",
                 "--disable-dev-shm-usage", f"--user-agent={AGENT}", f"--user-data-dir={home}/profile",
                 f"http://127.0.0.1:{host.server_port}/reader/"],
                stdin=subprocess.DEVNULL, stdout=log, stderr=log, env={**os.environ, "HOME": home})
            try:
                with host.moved:
                    host.moved.wait_for(lambda: host.canvases and host.past_first(), WITHIN)
            finally:
                page.terminate()
                try:
                    page.wait(15)
                except subprocess.TimeoutExpired:
                    page.kill()
                    page.wait()
        host.shutdown()
        if "main.dart.wasm" in host.loaded or "main.dart.js" not in host.loaded:
            sys.exit(f"reader_firefox_canvas: Firefox would load {sorted(host.loaded) or 'no reader'}, not main.dart.js")
        if not host.canvases:
            sys.exit(f"reader_firefox_canvas: the reader drew nothing with WebGL in {WITHIN} seconds.\n"
                     + (Path(home) / "browser.log").read_text()[-2000:])
        plain = [it for it in host.canvases if not it["antialias"]]
        if plain:
            sys.exit(f"reader_firefox_canvas: in Firefox on NVIDIA the reader draws on {plain[0]}, which isn't antialiased. "
                     "Glass then takes hundreds of milliseconds a frame on some computers. See flutter_bootstrap.js and #362.")
        print(f"In Firefox on NVIDIA the reader draws on an antialiased canvas: {host.canvases}")


if __name__ == "__main__":
    main()
