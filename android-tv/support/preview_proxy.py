"""Expose an existing HTTPS gateway to a debug app via localhost and adb reverse."""
import argparse
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import ssl
from urllib.parse import urlsplit


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gateway", help="The HTTPS Wordperch base URL")
    parser.add_argument("--ca", help="The verified gateway CA, if privately issued")
    parser.add_argument("--port", type=int, default=5187)
    args = parser.parse_args()
    gateway = urlsplit(args.gateway)
    if gateway.scheme != "https" or not gateway.hostname or gateway.username or gateway.query or gateway.fragment:
        parser.error("Use an HTTPS Wordperch base URL.")
    tls = ssl.create_default_context(cafile=args.ca)

    class Handler(BaseHTTPRequestHandler):
        def proxy(self):
            if not self.path.startswith(("/library", "/covers/", "/notes", "/resume", "/tv/")):
                self.send_error(404)
                return
            size = int(self.headers.get("Content-Length", 0))
            if not 0 <= size <= 16000:
                self.send_error(413)
                return
            upstream = http.client.HTTPSConnection(gateway.hostname, gateway.port, context=tls, timeout=105)
            try:
                body = self.rfile.read(size) if size else None
                headers = {h: self.headers[h] for h in ("Content-Type", "Authorization") if h in self.headers}
                upstream.request(self.command, gateway.path.rstrip("/") + self.path, body=body, headers=headers)
                response = upstream.getresponse()
                payload = response.read(12_000_001)
                if len(payload) > 12_000_000:
                    self.send_error(502, "Gateway response is too large.")
                    return
                self.send_response(response.status)
                self.send_header("Content-Type", response.getheader("Content-Type", "application/json"))
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)
            except (OSError, http.client.HTTPException):
                self.send_error(502, "Could not reach the Wordperch gateway.")
            finally:
                upstream.close()

        do_GET = proxy
        do_POST = proxy

    ThreadingHTTPServer(("127.0.0.1", args.port), Handler).serve_forever()


if __name__ == "__main__":
    main()
