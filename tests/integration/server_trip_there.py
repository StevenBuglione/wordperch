"""What server_trip.py runs inside its virtual machine, on made-up people and keys (#80).

    python3 trip.py mark JAR       the mark of the sign-in in a curl cookie jar, which is all an app keeps of it
    python3 trip.py counts         how many rows each table has
    python3 trip.py keys KEY       every stored provider key, opened with this key file as the server would
    python3 trip.py listen         a push service on this machine's own address: prints it, then each message in trip.heard
    python3 trip.py speak          a voice service that only this machine reaches: prints it, then what it was sent in trip.spoken

Debian's and Ubuntu's cloud images have the Python package cryptography.
"""
from base64 import urlsafe_b64encode
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import socket
import sqlite3
import sys

from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.hazmat.primitives.ciphers.aead import AESGCM
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

DATABASE = Path.home() / ".local/share/wordperch/data/state/wordperch.sqlite3"
SECRET = b"a push secret 16"


def opened():
    return sqlite3.connect(f"file:{DATABASE}?mode=ro", uri=True)


def text(data):
    return urlsafe_b64encode(data).decode().rstrip("=")


def mark(jar):
    for line in Path(jar).read_text().splitlines():
        part = line.split("\t")
        if len(part) > 6 and part[5] == "wordperch-reader":
            return text(hashlib.sha256(part[6].encode()).digest())
    raise SystemExit("no sign-in in the jar")


def counts():
    db = opened()
    names = db.execute("SELECT name FROM sqlite_master WHERE type='table' AND sql NOT LIKE 'CREATE VIRTUAL%'").fetchall()
    return {name: db.execute(f'SELECT count(*) FROM "{name}"').fetchone()[0] for name, in names}


def fields(data):
    """The numbered fields of a protobuf message, which is what a Tink key file is."""
    at = 0

    def number():
        nonlocal at
        value = shift = 0
        while True:
            byte = data[at]
            at += 1
            value |= (byte & 127) << shift
            shift += 7
            if byte < 128:
                return value
    while at < len(data):
        tag = number()
        if tag & 7 == 0:
            yield tag >> 3, number()
        else:
            assert tag & 7 == 2, tag
            size = number()
            yield tag >> 3, data[at:at + size]
            at += size


def installation(file):
    keys = {}
    for what, key in fields(Path(file).read_bytes()):
        if what == 2:
            parts = dict(fields(key))
            keys[b"\x01" + parts[3].to_bytes(4, "big")] = dict(fields(dict(fields(parts[1]))[2]))[3]
    return keys


def tried(key, sealed, context):
    try:
        return AESGCM(key).decrypt(sealed[:12], sealed[12:], context.encode())
    except InvalidTag:
        return None


def stored(file):
    keys, db = installation(file), opened()
    kept = db.execute("SELECT count(*) FROM sqlite_master WHERE name='reader_vault_key_before'").fetchone()[0]
    locks = db.execute("SELECT principal_id, wrapped_key FROM reader_vault_key").fetchall()
    before = db.execute("SELECT principal_id, wrapped_key FROM reader_vault_key_before").fetchall() if kept else []
    found = {}
    for reader, handle, kind, provider, sealed in db.execute(
            "SELECT principal_id, handle, kind, provider, ciphertext FROM reader_credential"):
        plain = None
        for owner, lock in locks + before:
            if plain is None and owner == reader and lock[:5] in keys:
                inner = tried(keys[lock[:5]], lock[5:], f"wordperch.vault-key/v1/{reader}")
                plain = inner and tried(inner, sealed[1:], f"wordperch.vault/v1/{reader}/{handle}/{kind}/{provider}")
        found[f"{reader} {provider}"] = plain and plain.decode()
    return {"opened": found, "aside": len(before) if kept else None}


def stretched(salt, secret, info, size):
    first = hmac.digest(salt, secret, "sha256")
    return hmac.digest(first, info + b"\x01", "sha256")[:size]


def listen():
    """RFC 8291: the message is readable only with the key pair made here."""
    pair = ec.generate_private_key(ec.SECP256R1())
    ours = pair.public_key().public_bytes(Encoding.X962, PublicFormat.UncompressedPoint)

    class Service(BaseHTTPRequestHandler):
        def do_POST(self):
            body = self.rfile.read(int(self.headers["Content-Length"]))
            salt, size = body[:16], body[20]
            theirs, sealed = body[21:21 + size], body[21 + size:]
            shared = pair.exchange(ec.ECDH(), ec.EllipticCurvePublicKey.from_encoded_point(ec.SECP256R1(), theirs))
            key = stretched(SECRET, shared, b"WebPush: info\x00" + ours + theirs, 32)
            plain = AESGCM(stretched(salt, key, b"Content-Encoding: aes128gcm\x00", 16)).decrypt(
                stretched(salt, key, b"Content-Encoding: nonce\x00", 12), sealed, None)
            with Path("trip.heard").open("a") as heard:
                heard.write(plain.rstrip(b"\x00")[:-1].decode() + "\n")
            self.send_response(201)
            self.end_headers()

        def log_message(self, *_):
            pass

    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        # The virtual machine has no way out, only this neighbour. Connecting a UDP socket sends nothing.
        probe.connect(("10.0.2.2", 9))
        address = probe.getsockname()[0]
    server = HTTPServer((address, 0), Service)
    Path("trip.heard").touch()
    print(json.dumps({"endpoint": f"http://{address}:{server.server_port}/bob", "p256dh": text(ours), "auth": text(SECRET)}),
          flush=True)
    server.serve_forever()


def speak():
    key = "made-up-voice-key"

    class Voice(BaseHTTPRequestHandler):
        def answers(self, status, kind, body):
            self.send_response(status)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            known = self.headers.get("Authorization") == f"Bearer {key}"
            self.answers(200 if known else 401, "application/json", json.dumps({"voices": ["alto"] if known else []}).encode())

        def do_POST(self):
            body = self.rfile.read(int(self.headers["Content-Length"]))
            if self.headers.get("Authorization") != f"Bearer {key}":
                self.answers(401, "application/json", b"{}")
                return
            with Path("trip.spoken").open("a") as spoken:
                spoken.write(json.dumps(json.loads(body)) + "\n")
            self.answers(200, "audio/mpeg", b"audio of the passage")

        def log_message(self, *_):
            pass

    server = HTTPServer(("127.0.0.1", 0), Voice)
    Path("trip.spoken").touch()
    print(json.dumps({"address": f"http://127.0.0.1:{server.server_port}", "key": key}), flush=True)
    server.serve_forever()


if __name__ == "__main__":
    what, *more = sys.argv[1:]
    if what == "listen":
        listen()
    elif what == "speak":
        speak()
    elif what == "mark":
        print(mark(*more))
    else:
        print(json.dumps({"counts": counts, "keys": stored}[what](*more)))
