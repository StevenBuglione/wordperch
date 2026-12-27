"""Asks Safari in a booted iPhone simulator which audiobook formats it opens (#127). Run on the Mac under its lock.

    tools/dev/lock mac -- tools/dev/remote run mac --role ios -- python3 tests/integration/safari_formats.py [SIMULATOR]

Safari plays only after a touch, and nothing here can touch the page. So this shows that a generated file opens, has the
right length and moves to a chapter. It doesn't show that anything is heard. The page is served to the simulator only.
"""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import base64
import json
import queue
import re
import subprocess
import sys
import threading

TALES = Path(__file__).resolve().parents[1] / "fixtures/audiobooks"
TYPES = {"m4b": "audio/mp4", "m4a": "audio/mp4", "mp3": "audio/mpeg", "flac": "audio/flac",
         "ogg": "audio/ogg; codecs=vorbis",
         "opus": "audio/ogg; codecs=opus"}
# What the reader itself opens when a browser's answer can't be trusted, in the way it opens it.
SILENT = {name: f"data:{TYPES[name].split(';')[0]};base64,"
          + base64.b64encode((Path(__file__).resolve().parents[2] / f"apps/flutter/assets/quiet.{name}").read_bytes()).decode()
          for name in ("m4a", "ogg", "opus")}
PAGE = """<!DOCTYPE html><meta name="viewport" content="width=device-width"><h1>WordPerch sounds</h1><script>
const types = %s, silent = %s, wait = (a, name) => new Promise(done => {
  const end = said => { clearTimeout(late); done(said); }, late = setTimeout(() => done('nothing after 10 s'), 10000);
  a.addEventListener(name, () => end(''), {once: true});
  a.addEventListener('error', () => end('error ' + (a.error?.code ?? '') + ' ' + (a.error?.message ?? '')), {once: true});
});
(async () => {
  const found = {browser: navigator.userAgent, formats: {}, silent: {}};
  for (const [name, type] of Object.entries(types)) {
    const a = document.createElement('audio'), said = {claims: a.canPlayType(type)};
    a.preload = 'auto';
    const opened = wait(a, 'loadedmetadata');
    a.src = '/tale.' + name;
    a.load();
    said.problem = await opened;
    said.length = a.duration;
    if (!said.problem) {
      const moved = wait(a, 'seeked');
      a.currentTime = 9.5;
      said.problem = await moved;
      said.at = a.currentTime;
    }
    found.formats[name] = said;
  }
  for (const [name, address] of Object.entries(silent)) {
    const a = document.createElement('audio');
    a.muted = true;
    a.preload = 'metadata';
    const opened = wait(a, 'loadedmetadata'), began = performance.now();
    a.src = address;
    a.load();
    found.silent[name] = {problem: await opened, ms: Math.round(performance.now() - began)};
  }
  await fetch('/said', {method: 'POST', body: JSON.stringify(found)});
})();
</script>""" % (json.dumps(TYPES), json.dumps(SILENT))
answers = queue.Queue()


class Shelf(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        answers.put(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        self.send_response(204)
        self.end_headers()

    def do_GET(self):
        name = self.path.removeprefix("/tale.")
        if name not in TYPES:
            return self.reply(200 if self.path == "/" else 404, "text/html; charset=utf-8", PAGE.encode())
        whole = (TALES / f"tale.{name}").read_bytes()
        span = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        if not span:
            return self.reply(200, TYPES[name], whole)
        start, end = int(span[1]), min(int(span[2] or len(whole)), len(whole) - 1)
        self.reply(206, TYPES[name], whole[start:end + 1], {"Content-Range": f"bytes {start}-{end}/{len(whole)}"})

    def reply(self, status, kind, body, more={}):
        self.send_response(status)
        for key, value in {"Content-Type": kind, "Content-Length": len(body), "Accept-Ranges": "bytes", **more}.items():
            self.send_header(key, str(value))
        self.end_headers()
        self.wfile.write(body)


def main():
    simulator = sys.argv[1] if sys.argv[1:] else "booted"
    server = ThreadingHTTPServer(("127.0.0.1", 0), Shelf)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    subprocess.run(["xcrun", "simctl", "openurl", simulator, f"http://127.0.0.1:{server.server_port}/"], check=True)
    said = answers.get(timeout=120)
    print("browser:", said["browser"])
    for name, one in said["formats"].items():
        well = not one["problem"] and abs((one["length"] or 0) - 12) < 1 and abs(one["at"] - 9.5) < .5
        print("ok " if well else "NOT", name, one)
    for name, one in said["silent"].items():
        print("silent", name, one)


if __name__ == "__main__":
    main()
