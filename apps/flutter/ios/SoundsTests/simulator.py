"""Drives the check app in a disposable simulator against a slow server on this Mac."""
import http.server
import json
import pathlib
import re
import subprocess
import sys
import threading
import time

DEVICE, BUNDLE = sys.argv[1:]
SIZE, SPEED, STEP, MANY = 12_000_000, 800_000, 50_000, 10
START = time.time()
asked, ended = [], []
lock = threading.Lock()
now = most = 0
refuse = {("ferry", 3): [503]}


def sound(part):
    return bytes((i * 7 + part) % 251 for i in range(251)) * (SIZE // 251 + 1)


class Server(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def answer(self, status, code):
        body = json.dumps({"code": code}).encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        global now, most
        counted = True
        recording, part = self.path.strip("/").split("/")
        part, span = int(part), self.headers.get("Range")
        with lock:
            asked.append((recording, part, span, round(time.time() - START, 1)))
            now += 1
            most = max(most, now)
        try:
            if self.headers.get("Cookie") != "session=ann":
                return self.answer(401, "signed_out")
            if refuse.get((recording, part)):
                return self.answer(refuse[(recording, part)].pop(), "away")
            start = int(re.match(r"bytes=(\d+)-", span)[1]) if span else 0
            body = sound(part)[start:SIZE]
            self.send_response(206 if span else 200)
            self.send_header("ETag", '"one"')
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Length", str(len(body)))
            if span:
                self.send_header("Content-Range", f"bytes {start}-{SIZE - 1}/{SIZE}")
            self.end_headers()
            for at in range(0, len(body), STEP):
                time.sleep(STEP / SPEED)
                if at + STEP >= len(body):
                    counted = self.left()
                self.wfile.write(body[at:at + STEP])
            with lock:
                ended.append((recording, part, round(time.time() - START, 1)))
        except OSError:
            with lock:
                ended.append((recording, part, "cut"))
        finally:
            if counted:
                self.left()

    def left(self):
        global now
        with lock:
            now -= 1
        return False


def simctl(*args):
    return subprocess.run(["xcrun", "simctl", *args], check=True, capture_output=True, text=True, timeout=90).stdout.strip()


def launch(stage, **given):
    subprocess.run(["xcrun", "simctl", "terminate", DEVICE, BUNDLE], capture_output=True, timeout=90)
    words = [word for key, value in {"stage": stage, "port": port, **given}.items() for word in (f"-{key}", str(value))]
    simctl("launch", DEVICE, BUNDLE, *words)


def until(what, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if what():
            return True
        time.sleep(1)
    return False


def check(held, what):
    print(("ok: " if held else "FAILED: ") + what, flush=True)
    if not held:
        print("asked", asked, "\nended", ended, "\n" + (support / "check.log").read_text())
        sys.exit(1)


def right(recording, part):
    file = support / "recordings" / recording / str(part)
    return file.exists() and file.read_bytes() == sound(part)[:SIZE]


def seen():
    file = support / "seen.json"
    file.unlink(missing_ok=True)
    launch("look")
    until(file.exists, 30)
    return json.loads(file.read_text())


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Server)
server.handle_error = lambda *_: None
port = server.server_port
threading.Thread(target=server.serve_forever, daemon=True).start()
support = pathlib.Path(simctl("get_app_container", DEVICE, BUNDLE, "data")) / "Library/Application Support"

(support / "recordings/ferry").mkdir(parents=True)
(support / "recordings/ferry/1").write_bytes(sound(1)[:5_000_000])
launch("order", recording="ferry", parts=MANY, bytes=SIZE, half=1, cookie="session=ann")
time.sleep(4)
simctl("launch", DEVICE, "com.apple.Preferences")
came = until(lambda: all(right("ferry", part) for part in range(MANY)), 400)
print("asked", asked, "\nended", ended, "\n" + (support / "check.log").read_text())
check(came, f"{MANY} files arrive while another app is in front")
check(most <= 2, f"at most two at a time ({most})")
check(any(one[:3] == ("ferry", 1, "bytes=5000000-") for one in asked), "the half-saved file goes on from its end")
check(sum(one[:2] == ("ferry", 3) for one in asked) == 2, "a server that is away is asked again")
answers = seen()["answers"]
check(sorted(one["part"] for one in answers if one["stored"]) == list(range(MANY)), "each file is reported once")
check(seen()["answers"] == [], "and only once")

launch("order", recording="quay", parts=2, bytes=SIZE, half=-1, cookie="session=ann")
time.sleep(4)
simctl("terminate", DEVICE, BUNDLE)
gone = time.time() - START
until(lambda: sum(one[0] == "quay" for one in ended) >= 2, 90)
print("closed at", round(gone, 1), "ended", ended[-2:])
launch("wait")
check(until(lambda: right("quay", 0) and right("quay", 1), 60), "files of a closed app are in place at the next start")
seen()

launch("order", recording="pier", parts=3, bytes=SIZE, half=-1, cookie="session=old")
time.sleep(6)
answers = seen()["answers"]
check(sorted((one["part"], one["status"], one["stored"]) for one in answers) == [(part, 401, False) for part in range(3)],
      "a signed-out answer is no file")
check(sum(one[0] == "pier" for one in asked) <= 3, "and is not asked for again and again")
check(not (support / "recordings/pier").exists(), "and leaves nothing")

left = time.time() - START + 8
launch("leave", recording="wharf", parts=3, bytes=SIZE, half=-1, cookie="session=ann")
time.sleep(16)
check([one[2] for one in ended if one[0] == "wharf"] == ["cut"] * sum(one[0] == "wharf" for one in asked), "another reader ends what was running")
check(all(one[0] != "wharf" or one[3] < left for one in asked) and not (support / "recordings/wharf").exists(),
      "nothing more is fetched, nothing is stored")
