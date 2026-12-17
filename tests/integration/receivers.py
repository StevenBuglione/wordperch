"""Stand-ins for the services a server posts to on its own (#267): push services, the owner's push relay, webhooks
and Readwise. They record every request and answer as a test tells them to. No real service is ever contacted.

    with Receivers() as receivers:
        env.update(receivers.env())          # point a server at them
        receivers.answer("/push/a", 410)     # the next request to /push/a is answered 410
        receivers.requests("/push/")         # what reached them, oldest first

Two listeners share one record:
- `outside`, on this machine's own network address (never loopback), plays the services a reader names: push
  services and webhooks. A server refuses to post to loopback even when the owner allows their home network, so
  this one listens where WORDPERCH_PUSH_ALLOW_PRIVATE and WORDPERCH_AUTOMATION_ALLOW_PRIVATE let it reach.
- `local`, on 127.0.0.1, plays the services the owner configures: the relay (WORDPERCH_PUSH_RELAY may be loopback)
  and Readwise, and OpenRouter under /openrouter/ (tests/integration/router.py answers it). It also serves the control
interface.

Over HTTP below {local}/control (what crates/wordperch-conformance does):
    GET  /control/requests?prefix=/push/   every recorded request whose path starts with the prefix, oldest first:
                                           {"listener", "method", "path", "headers": [[name, value]...], "body"
                                           (base64), "at" (Unix seconds, fractional)}
    POST /control/answer                   {"path", "status", "body", "headers": {name: value}, "count"}: how the next
                                           `count` requests to that path are answered (default: 201 for /push/, else
                                           200, with no body)
    POST /control/clear                    {"prefix"}: forgets the requests and answers under a prefix
Only this machine reaches the control interface; the outside listener answers nothing but recorded requests.
"""
from base64 import b64encode
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Lock, Thread
from urllib.parse import parse_qs, urlsplit
import json
import socket
import time

import router

RELAY_SECRET = "relay-secret-for-tests-only-" + "0" * 16


def own_address():
    """This machine's address on its network: the source a UDP socket would use (connecting one sends nothing)."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        probe.connect(("192.0.2.1", 9))
        address = probe.getsockname()[0]
    if address.startswith("127.") or address == "0.0.0.0":
        raise RuntimeError("receivers: this machine has no network address besides loopback")
    return address


class Receivers:
    def __init__(self):
        self.lock = Lock()
        self.seen, self.answers = [], {}
        self.address = own_address()
        self.outside = ThreadingHTTPServer((self.address, 0), self._handler("outside"))
        self.local = ThreadingHTTPServer(("127.0.0.1", 0), self._handler("local"))
        for server in (self.outside, self.local):
            server.daemon_threads = True
        self.threads = [Thread(target=s.serve_forever, name=f"receivers-{n}", daemon=True)
                        for n, s in (("outside", self.outside), ("local", self.local))]
        self.relay_secret = RELAY_SECRET

    def start(self):
        for thread in self.threads:
            thread.start()
        return self

    def stop(self):
        for server in (self.outside, self.local):
            server.shutdown()
            server.server_close()

    def __enter__(self):
        return self.start()

    def __exit__(self, *_):
        self.stop()

    @property
    def outside_origin(self):
        return f"http://{self.address}:{self.outside.server_port}"

    @property
    def local_origin(self):
        return f"http://127.0.0.1:{self.local.server_port}"

    def env(self):
        """What a server needs to reach them: the relay and Readwise on loopback, the home network allowed for push
        services and webhooks, and a push round every two seconds so tests need not wait a minute."""
        return {
            "WORDPERCH_PUSH_RELAY": f"{self.local_origin}/relay/",
            "WORDPERCH_PUSH_RELAY_SECRET": self.relay_secret,
            "WORDPERCH_PUSH_ALLOW_PRIVATE": "true",
            "WORDPERCH_PUSH_ROUND_SECONDS": "2",
            "WORDPERCH_AUTOMATION_ALLOW_PRIVATE": "true",
            "WORDPERCH_AUTOMATION_READWISE_URL": f"{self.local_origin}/readwise/",
            "WORDPERCH_OPENROUTER_BASE": f"{self.local_origin}{router.PREFIX}",
            "WORDPERCH_OPENROUTER_MODELS_URL": f"{self.local_origin}{router.PREFIX}/models",
        }

    def describe(self):
        return {"control": f"{self.local_origin}/control", "outside": self.outside_origin,
                "local": self.local_origin, "relay_secret": self.relay_secret,
                "openrouter": f"{self.local_origin}{router.PREFIX}"}

    def answer(self, path, status, body="", headers=None, count=1):
        with self.lock:
            self.answers.setdefault(path, []).extend([(status, body, headers or {})] * count)

    def requests(self, prefix=""):
        with self.lock:
            return [r for r in self.seen if r["path"].startswith(prefix)]

    def clear(self, prefix):
        with self.lock:
            self.seen = [r for r in self.seen if not r["path"].startswith(prefix)]
            self.answers = {p: a for p, a in self.answers.items() if not p.startswith(prefix)}

    def _next_answer(self, path, method="GET", headers=()):
        with self.lock:
            queued = self.answers.get(path)
            if queued:
                return queued.pop(0)
        if (routed := router.answer(method, path, headers)) is not None:
            return routed
        return (201 if path.startswith("/push/") else 200), "", {}

    def _handler(self, listener):
        receivers = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *_):
                pass

            def _body(self):
                length = int(self.headers.get("Content-Length") or 0)
                return self.rfile.read(length) if length else b""

            def _reply(self, status, body=b"", headers=None):
                self.send_response(status)
                for name, value in (headers or {}).items():
                    self.send_header(name, value)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def _control(self, body):
                url = urlsplit(self.path)
                action = url.path.removeprefix("/control/")
                if self.command == "GET" and action == "requests":
                    prefix = parse_qs(url.query).get("prefix", [""])[0]
                    return self._reply(200, json.dumps(receivers.requests(prefix)).encode(),
                                       {"Content-Type": "application/json"})
                asked = json.loads(body or b"{}")
                if self.command == "POST" and action == "answer":
                    receivers.answer(asked["path"], int(asked["status"]), asked.get("body", ""),
                                     asked.get("headers"), int(asked.get("count", 1)))
                elif self.command == "POST" and action == "clear":
                    receivers.clear(asked.get("prefix", ""))
                else:
                    return self._reply(404)
                return self._reply(204)

            def _any(self):
                body = self._body()
                if listener == "local" and self.path.startswith("/control/"):
                    return self._control(body)
                record = {"listener": listener, "method": self.command, "path": self.path,
                          "headers": [[k.lower(), v] for k, v in self.headers.items()],
                          "body": b64encode(body).decode(), "at": time.time()}
                with receivers.lock:
                    receivers.seen.append(record)
                status, text, headers = receivers._next_answer(self.path, self.command, record["headers"])
                self._reply(status, text.encode(), headers)

            do_GET = do_POST = do_PUT = do_DELETE = do_PATCH = _any

        return Handler


if __name__ == "__main__":
    with Receivers() as running:
        print(json.dumps({"describe": running.describe(), "env": running.env()}, indent=2), flush=True)
        try:
            while True:
                time.sleep(3600)
        except KeyboardInterrupt:
            pass
