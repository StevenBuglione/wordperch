"""The voice service for a call from the Android app: a loopback relay in front of a test server.

It passes every request on, except the two a call needs. Those it answers itself, so no provider is reached. The
microphone, its echo filter and the controls are the app's own."""
import base64
from contextlib import contextmanager
import hashlib
import json
import socket
import struct
import threading
import time

AGENT = dict(id="server", name="Home voice", destination="voice.home:8000", kept="Nothing", paidBy="OWNER",
             languages=[], voices=[], typed=True, interrupts=True, actions=["bookmark", "note", "back"])
AGENTS, LIVE = "/api/v2/me/voice/agents", "/api/v2/me/voice/live"


def head_of(connection):
    head = b""
    while b"\r\n\r\n" not in head:
        part = connection.recv(65536)
        if not part:
            return None, b""
        head += part
    head, _, rest = head.partition(b"\r\n\r\n")
    return head.decode("latin-1").split("\r\n"), rest


class Line:
    """The service's end of one call."""

    def __init__(self, connection):
        self.connection = connection
        self.commands, self.sound = [], []
        self.closed = False
        self.sending = threading.Lock()

    def exactly(self, size):
        data = b""
        while len(data) < size:
            part = self.connection.recv(size - len(data))
            if not part:
                raise ConnectionError
            data += part
        return data

    def listen(self):
        try:
            while True:
                first, second = self.exactly(2)
                size = second & 127
                if size > 125:
                    size = int.from_bytes(self.exactly(2 if size == 126 else 8), "big")
                mask = self.exactly(4) if second & 128 else bytes(4)
                data = bytes(byte ^ mask[at % 4] for at, byte in enumerate(self.exactly(size)))
                kind = first & 15
                if kind == 8:
                    return
                if kind == 9:
                    self.frame(10, data)
                elif kind == 2:
                    self.sound.append((time.monotonic(), data))
                elif kind == 1:
                    self.commands.append(json.loads(data))
                    if self.commands[-1]["type"] == "open":
                        self.say(type="connected", numbered=True, actions=AGENT["actions"], live=True)
        except OSError:
            pass
        finally:
            self.closed = True

    def frame(self, kind, data):
        size = (bytes([len(data)]) if len(data) < 126 else b"\x7e" + struct.pack(">H", len(data)) if len(data) < 65536
                else b"\x7f" + struct.pack(">Q", len(data)))
        with self.sending:
            self.connection.sendall(bytes([128 | kind]) + size + data)

    def say(self, **message):
        self.frame(1, json.dumps(message).encode())

    def answer(self, turn, seconds):
        """An answer of silence, as long as asked."""
        self.say(type="speech", turn=turn, answer=turn - 1)
        self.say(type="heard", turn=turn, text="Who is Mara?", final=True)
        self.say(type="speaking", answer=turn)
        for _ in range(int(seconds * 10)):
            self.frame(2, bytes(4800))

    def told(self, kind):
        return [command for command in self.commands if command["type"] == kind]


class Relay:
    def __init__(self, origin):
        host, port = origin.removeprefix("http://").split(":")
        self.server = host, int(port)
        self.allowed = False
        self.calls = []
        self.door = socket.create_server(("127.0.0.1", 0))
        self.origin = f"http://{host}:{self.door.getsockname()[1]}"
        threading.Thread(target=self.serve, daemon=True).start()

    def serve(self):
        while True:
            try:
                connection, _ = self.door.accept()
            except OSError:
                return
            threading.Thread(target=self.one, args=(connection,), daemon=True).start()

    def one(self, connection):
        with connection:
            try:
                lines, rest = head_of(connection)
                if lines is None:
                    return
                path = lines[0].split()[1].partition("?")[0]
                if path == LIVE:
                    self.call(connection, lines)
                elif path.startswith(AGENTS):
                    self.agents(connection, lines, rest)
                else:
                    self.forward(connection, lines, rest)
            except OSError:
                pass

    def call(self, connection, lines):
        key = next(line.split(":", 1)[1].strip() for line in lines if line.lower().startswith("sec-websocket-key:"))
        accept = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
        connection.sendall(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                            f"Sec-WebSocket-Accept: {accept}\r\n\r\n").encode())
        line = Line(connection)
        self.calls.append(line)
        line.listen()

    def agents(self, connection, lines, rest):
        size = next((int(line.split(":")[1]) for line in lines if line.lower().startswith("content-length:")), 0)
        while len(rest) < size:
            rest += connection.recv(65536)
        if lines[0].startswith("PUT"):
            self.allowed = True
        body = json.dumps(dict(chosen="server", agents=[dict(AGENT, allowed=self.allowed)])).encode()
        connection.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n"
                           + f"Content-Length: {len(body)}\r\n\r\n".encode() + body)

    def forward(self, connection, lines, rest):
        origin = f"{self.server[0]}:{self.server[1]}"
        kept = [line.replace(self.origin.removeprefix("http://"), origin) for line in lines
                if not line.lower().startswith("connection:")]
        with socket.create_connection(self.server) as server:
            server.sendall("\r\n".join([*kept, "Connection: close"]).encode("latin-1") + b"\r\n\r\n" + rest)
            threading.Thread(target=self.pour, args=(connection, server), daemon=True).start()
            self.pour(server, connection)

    @staticmethod
    def pour(source, target):
        try:
            while part := source.recv(65536):
                target.sendall(part)
        except OSError:
            pass


@contextmanager
def voice_relay(origin):
    relay = Relay(origin)
    try:
        yield relay
    finally:
        relay.door.close()
