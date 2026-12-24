"""Exercise the production Flutter sign-in screen in fresh Mobile Safari simulators on macOS."""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import ssl
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread
import time
from urllib.parse import urlsplit
from uuid import uuid4

from flutter_apple import BUILD, HOST, sim
from runpy import run_path

WEB = BUILD / "reader"
OUT = BUILD / "safari-check"
APPLICATION = {"/reader/main.dart.js", "/reader/main.dart.wasm"}
CODE = APPLICATION | {"/reader/flutter_bootstrap.js"}


class Fixture(SimpleHTTPRequestHandler):
    def __init__(self, *args):
        super().__init__(*args, directory=str(WEB))

    def log_message(self, *args):
        pass

    def end_headers(self):
        # Prevent the HTTP cache from satisfying the second launch.
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_GET(self):
        path = urlsplit(self.path).path
        self.server.requested.add(path)
        if path in CODE and self.server.block_scripts:
            self.send_error(503)
            return
        if path.startswith("/reader/"):
            self.path = path[len("/reader"):]
            super().do_GET()
            return
        values = {
            "/api/v2/setup/status": {"state": "ready"},
            "/api/v2/capabilities": {"libraryConfigured": True},
            "/api/v2/auth/methods": {"wordPerch": True, "kavita": False},
        }
        if path in ("/api/v2/me", "/api/v2/admin/overview"):
            self.send_response(401)
            data = b"{}"
        elif path in values:
            self.send_response(200)
            data = json.dumps(values[path]).encode()
        else:
            self.send_error(404)
            return
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def secure(server, tmp):
    def openssl(*args):
        subprocess.run(["openssl", *args], cwd=tmp, check=True, stderr=subprocess.DEVNULL)

    key = ("-newkey", "rsa:2048", "-nodes")
    openssl("req", "-x509", *key, "-days", "1", "-subj", "/CN=WordPerch Simulator Test",
            "-addext", "basicConstraints=critical,CA:TRUE", "-keyout", "root.key", "-out", "root.pem")
    openssl("req", "-new", *key, "-subj", f"/CN={HOST}", "-keyout", "host.key", "-out", "host.csr")
    (tmp / "host.ext").write_text(f"subjectAltName=IP:{HOST}\nbasicConstraints=CA:FALSE\n"
                                  "extendedKeyUsage=serverAuth\nkeyUsage=digitalSignature,keyEncipherment\n")
    openssl("x509", "-req", "-in", "host.csr", "-CA", "root.pem", "-CAkey", "root.key",
            "-CAcreateserial", "-days", "1", "-sha256", "-extfile", "host.ext", "-out", "host.pem")
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(tmp / "host.pem", tmp / "host.key")
    server.socket = context.wrap_socket(server.socket, server_side=True)


def exercise(server, runtime, kind, name, root):
    identifier = sim("create", "WordPerch-Safari-" + uuid4().hex, "com.apple.CoreSimulator.SimDeviceType." + kind, runtime)
    try:
        sim("bootstatus", identifier, "-b")
        sim("keychain", identifier, "add-root-cert", root)
        origin = f"https://{HOST}:{server.server_port}/reader/"
        for stage, suffix in [("fresh", ""), ("cached", "index.html?launch=2")]:
            server.block_scripts = stage == "cached"
            server.requested.clear()
            sim("openurl", identifier, origin + suffix)
            for _ in range(90):
                if "/api/v2/auth/methods" in server.requested:
                    break
                time.sleep(.4)
            time.sleep(3)
            screenshot = OUT / f"{name}-{stage}.png"
            sim("io", identifier, "screenshot", screenshot)
            print(name, stage, "received", len(server.requested), "distinct requests", flush=True)
            assert "/api/v2/auth/methods" in server.requested
            if stage == "fresh":
                assert APPLICATION & server.requested
                assert {"/reader/flutter_bootstrap.js", "/reader/sw.js"} <= server.requested
            else:
                assert "/reader/index.html" in server.requested
            # A request alone does not prove Safari presented the first frame.
            subprocess.run(["swift", Path(__file__).with_name("flutter_signin.swift"), screenshot], check=True)
            print(name, stage, "rendered sign-in", flush=True)
    finally:
        try:
            sim("shutdown", identifier)
        finally:
            sim("delete", identifier)


def run():
    run_path(str(BUILD.parent / "tool/offline_shell.py"))["verify"](WEB)
    OUT.mkdir(exist_ok=True)
    runtimes = json.loads(sim("list", "runtimes", "-j"))["runtimes"]
    available = [r for r in runtimes if r["isAvailable"] and ".iOS-" in r["identifier"]]
    runtime = max(available, key=lambda r: tuple(map(int, r["version"].split("."))))["identifier"]
    print(runtime, flush=True)
    with TemporaryDirectory() as folder, ThreadingHTTPServer((HOST, 0), Fixture) as server:
        server.requested = set()
        secure(server, Path(folder))
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            for kind, name in [("iPhone-17-Pro", "phone"), ("iPad-Pro-11-inch-M5-12GB", "tablet")]:
                exercise(server, runtime, kind, name, Path(folder) / "root.pem")
        finally:
            server.shutdown()


if __name__ == "__main__":
    run()
