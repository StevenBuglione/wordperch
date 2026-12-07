"""Single-owner, ephemeral transport between the native app and the stock Even plug-in."""
import threading
import time
import uuid
from collections import deque


def identifier(value):
    if not isinstance(value, str) or str(uuid.UUID(value)) != value.lower():
        raise ValueError("Invalid session ID")
    return value.lower()


class PerchLink:
    def __init__(self, clock=time.monotonic):
        self.clock = clock
        self.changed = threading.Condition()
        self.host = self.peer = self.session = None
        self.host_at = self.peer_at = 0
        self.frame = None
        self.rev = self.shown = self.sequence = 0
        self.inputs = deque(maxlen=32)

    def exchange(self, role, data, wait=5):
        with self.changed:
            now = self.clock()
            client = identifier(data.get("client"))
            if role == "open":
                if self.host and self.host != client and now - self.host_at < 30:
                    return 409, {"error": "Another iPhone has an active session."}
                if self.host != client or now - self.host_at >= 30:
                    self.host, self.peer = client, None
                    self.session = str(uuid.uuid4())
                    self.frame = None
                    self.inputs.clear()
                    self.sequence = self.rev = self.shown = 0
                self.host_at = now
                self.changed.notify_all()
                return 200, {"connected": True}
            if not self.host or now - self.host_at >= 30:
                return 410, {"error": "Start a glasses session in Perch Gateway."}
            if role in ("frame", "host", "close"):
                if self.host != client:
                    return 403, {"error": "This session belongs to another iPhone."}
                self.host_at = now
                if role == "close":
                    self.host = self.peer = self.session = self.frame = None
                    self.inputs.clear()
                    self.changed.notify_all()
                    return 200, {"closed": True}
                if role == "frame":
                    revision = data.get("revision")
                    if type(revision) is not int or revision < 1:
                        raise ValueError("Invalid revision")
                    if revision > self.rev:
                        frame = data.get("frame")
                        if not isinstance(frame, dict) or not isinstance(frame.get("word"), str):
                            raise ValueError("Invalid frame")
                        self.frame, self.rev = frame, revision
                        self.changed.notify_all()
                    return 200, {"revision": self.rev}
                after = data.get("after", 0)
                if type(after) is not int:
                    raise ValueError("Invalid cursor")
                self.changed.wait_for(lambda: self.sequence > after or self.host != client, timeout=wait)
                if self.host != client:
                    return 410, {"error": "Session ended."}
                return 200, {"attached": bool(self.peer and self.clock()-self.peer_at < 15),
                             "shown": self.shown, "events": [e for e in self.inputs if e["id"] > after]}
            if role != "peer":
                return 404, {}
            if self.peer and self.peer != client and now-self.peer_at < 15:
                return 409, {"error": "Another glasses connection is active."}
            session = self.session
            if self.peer != client:
                self.peer = client
                self.shown = 0
                self.peer_sequence = 0
            self.peer_at = now
            same_session = data.get("session") == session
            shown = data.get("shown", 0) if same_session else 0
            if type(shown) is not int or not 0 <= shown <= self.rev:
                raise ValueError("Invalid display acknowledgement")
            self.shown = shown
            events = data.get("events", []) if same_session else []
            if not isinstance(events, list) or len(events) > 32:
                raise ValueError("Invalid input batch")
            for item in events:
                if not isinstance(item, dict):
                    raise ValueError("Invalid input")
                number, action = item.get("n"), item.get("action")
                if type(number) is not int or action not in ("tap","up","down","back","hold","home"):
                    raise ValueError("Invalid input")
                if number <= self.peer_sequence:
                    continue
                self.peer_sequence = number
                self.sequence += 1
                self.inputs.append({"id": self.sequence, "action": action, "revision": shown})
            self.changed.notify_all()
            self.changed.wait_for(lambda: self.rev > shown or self.session != session or not same_session, timeout=wait)
            if self.session != session:
                return 410, {"error":"Session ended."}
            return 200, {"session":session, "revision":self.rev, "frame":self.frame if self.rev > shown else None,
                         "ack":self.peer_sequence}
