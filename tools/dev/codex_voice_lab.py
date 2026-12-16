#!/usr/bin/env python3
"""Opt-in live qualification of WordPerch's existing local Codex App Server voice client.

The personal microphone is available only in the explicit interactive mode after a click.
The only allowed action is a single bookmark on a new synthetic reader's disposable book.
"""
from contextlib import contextmanager
from pathlib import Path
from threading import Thread
from urllib.parse import urlsplit
import base64
import json
import os
import queue
import re
import resource
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import wave

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools/dev'))
sys.path.insert(0, str(ROOT / 'tests/integration'))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).
from codex_voice_check import APP_VERSION, sandbox, require
import intelligence_demo as demo

SUITE = json.loads((ROOT / "tests/fixtures/voice-suite.json").read_text())
CASES = {case["id"]: case for case in SUITE["cases"]}
SAY = CASES["save"]["say"]
CANCEL = CASES["withdrawal"]["say"]
VERIFIED = "Your bookmark is saved."
PREFIX = "thread/realtime/"
# One record per turn. Only classes, flags, timings and counters. Never transcripts or identifiers.
TRACE = {}


def realtime_start(thread, offer):
    """Single-command voice overlay. Include neither reader content nor a predicted result."""
    return {
        "threadId":thread, "version":"v3", "outputModality":"audio",
        "includeStartupContext":False, "clientManagedHandoffs":True, "delegationAckFiller":False,
        "flushTranscriptTailOnSessionEnd":False, "backendReasoningStatus":False,
        "prompt":"You are the voice of the WordPerch reader. The reader speaks English. "
                 "Hand the reader's complete request to the client. WordPerch alone performs the action. "
                 "Stay silent until the client supplies the result. Speak only the exact supplied sentence, once. "
                 "Preserve its wording and noun. End the turn immediately. "
                 "No greeting, progress report, handoff announcement, extra details or follow-up question.",
        "transport":{"type":"webrtc","sdp":offer},
    }


def report(message):
    print(message, flush=True)


class UnverifiedReply(RuntimeError):
    """The server confirmed the write, but the spoken acknowledgment was ambiguous."""


class VoiceStopped(RuntimeError):
    """The reader cancelled the preview before the next operation."""


class NoCommand(RuntimeError):
    """No completed request arrived within the listening window."""


class NoMatch(RuntimeError):
    """A completed request was neither the save command nor a withdrawal."""


def mark(name):
    TRACE.setdefault("t", {})[name] = time.monotonic()


def words(text):
    return re.sub(r"[^a-z0-9]+", " ", text.lower()).strip()


def withdrawal(text):
    # Mirrors VoiceBookmarkTurn.withdrawal for classification only. Kotlin decides.
    return re.fullmatch(r"(?:please,? +)?(?:cancel(?: +that)?|stop|never ?mind|"
                        r"don['’]t +add +a +book ?mark(?: +here)?)[.!?]?", text.strip().lower()) is not None


def recognized(text):
    return "command" if command(text) else "withdrawal" if withdrawal(text) else "other"


def keep_signin():
    """Opt-in only. Without it every run uses an empty temporary profile and signs out."""
    return os.environ.get("WORDPERCH_LAB_KEEP_SIGNIN") == "1"


def kept_profile(create=True):
    """The developer's own kept Codex lab profile on this workstation. Never read its files."""
    path = lab_state.profile("codex", require)
    if create and not path.exists() and not path.is_symlink():
        path.parents[2].mkdir(parents=True, exist_ok=True)
        for folder in (path.parent.parent, path.parent, path):
            folder.mkdir(mode=0o700, exist_ok=True)
    require(not any(p.is_symlink() for p in (path, path.parent, path.parent.parent)),
            "The kept lab profile must not be a symlink")
    if not path.exists():
        return path
    info = path.lstat()
    require(path.is_dir() and info.st_uid == os.getuid() and info.st_mode & 0o777 == 0o700,
            "The kept lab profile must be a 0700 directory owned by you")
    require(not path.resolve().is_relative_to(ROOT.resolve()), "The kept lab profile must be outside the repository")
    return path


def seal(profile):
    # Codex writes its own files. Keep them private without opening them.
    for item in profile.rglob("*"):
        if item.is_symlink():
            continue
        item.chmod(0o700 if item.is_dir() else 0o600)


def check_active(cancelled):
    if cancelled and cancelled():
        raise VoiceStopped("Voice stopped")


class Client:
    def __init__(self, online, keep=False):
        require(not keep or online, "A kept sign-in is only for live runs")
        self.profile = kept_profile() if keep else None
        cmd = sandbox()
        if keep:
            # Replace the empty profile directory with the kept one. Nothing else is shared.
            pos = cmd.index("/home/check/.codex")
            require(cmd[pos-1] == "--dir", "Unexpected sandbox layout")
            cmd[pos-1:pos+1] = ["--bind", str(self.profile), "/home/check/.codex"]
        # Same digest-checked executable and empty private tmpfs as the offline test.
        # Expose DNS, public roots and networking for Codex's own managed sign-in and transport.
        pos = cmd.index("--clearenv")
        if online:
            cmd[pos:pos] = ["--share-net", "--ro-bind", "/etc/hosts", "/etc/hosts",
                        "--ro-bind", "/etc/resolv.conf", "/etc/resolv.conf",
                        "--ro-bind", "/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/certs/ca-certificates.crt"]
        cmd += ["app-server", "--listen", "stdio://", "--disable", "shell_tool",
                "-c", 'web_search="disabled"', "-c", 'cli_auth_credentials_store="file"',
                "-c", 'analytics.enabled=false']
        mask = os.umask(0o077)
        try:
            self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        finally:
            os.umask(mask)
        self.keep = keep
        self.had_session = False
        self.events = queue.Queue(512)
        self.backlog = []
        self.number = 0
        self.login_id = self.thread_id = None
        self.estimate = "unused"
        self.stopped = True
        self.logout_verified = False
        self.login_requested = self.login_completed = self.logged_in = self.active = False
        self.retired = set()
        Thread(target=self._read, daemon=True).start()

    def _read(self):
        try:
            while True:
                raw = self.p.stdout.readline(1048577)
                if not raw or len(raw) > 1048576:
                    break
                self.events.put(json.loads(raw), timeout=3)
        except Exception:
            pass
        finally:
            self.events.put(None)

    def send(self, packet):
        self.p.stdin.write(json.dumps(packet).encode() + b"\n")
        self.p.stdin.flush()

    def wait(self, match, timeout, cancelled=None):
        check_active(cancelled)
        end = time.monotonic() + timeout
        for i, event in enumerate(self.backlog):
            if match(event):
                return self.backlog.pop(i)
        while True:
            check_active(cancelled)
            remaining = end - time.monotonic()
            if remaining <= 0:
                raise RuntimeError("App Server timed out")
            try:
                event = self.events.get(timeout=min(.2, remaining) if cancelled else remaining)
            except queue.Empty:
                continue
            require(event, "App Server exited")
            params = event.get("params")
            if isinstance(params, dict) and params.get("threadId") in self.retired:
                continue  # Late lifecycle events from a stopped turn of the same sign-in.
            method = event.get("method", "")
            if method and "id" in event:
                self.send({"id":event["id"], "error":{"code":-32601, "message":"No tools allowed"}})
                raise RuntimeError("Unexpected tool request denied")
            if match(event):
                return event
            if method == PREFIX + "error":
                self.fail(event.get("params", {}))
            if method in (PREFIX + "sdp", "account/login/completed", PREFIX + "closed"):
                require(len(self.backlog) < 8, "Too many lifecycle events")
                self.backlog.append(event)

    @staticmethod
    def fail(error):
        # Never log raw provider diagnostics, account IDs, URLs, prompts or credentials.
        text = json.dumps(error).lower()
        markers = [x for x in ("quota", "rate limit", "unauthorized", "timeout", "403", "401", "429",
            "400", "500", "502", "503", "unsupported", "not supported", "invalid", "tls", "permission",
            "unavailable", "experimental", "entitlement", "sign in", "connection", "configuration") if x in text]
        raise RuntimeError("App Server refused operation (" + ", ".join(markers or ["unclassified"]) + ")")

    def call(self, method, params, timeout=15, cancelled=None):
        check_active(cancelled)
        self.number += 1
        self.send({"method":method, "params":params, "id":self.number})
        reply = self.wait(lambda event: event.get("id") == self.number and "method" not in event, timeout, cancelled)
        if "error" in reply:
            self.fail(reply["error"])
        return reply["result"]

    def account(self):
        return self.call("account/read", {"refreshToken": False})["account"]

    def initialize(self, any_account=False):
        self.call("initialize", {"clientInfo":{"name":"wordperch", "title":"WordPerch", "version":APP_VERSION},
                                 "capabilities":{"experimentalApi":True}})
        self.send({"method":"initialized"})
        account = self.account()
        if account is None:
            report("Isolated Codex App Server ready. Empty account verified.")
            return
        require(self.keep, "Refused an inherited account")
        if any_account:
            return
        # Only the kept managed plan session. Never an API key or another account type.
        require(account.get("type") == "chatgpt", "The kept profile holds another account type. Run --sign-out")
        self.logged_in = self.had_session = True
        report("Kept managed ChatGPT sign-in found. Skipping browser sign-in.")

    def login(self, cancelled):
        check_active(cancelled)
        self.login_requested = True
        # Prefer the provider's hosted completion page. The local success page
        # can include identity claims in its URL. Never inspect either callback.
        grant = self.call("account/login/start", {"type":"chatgpt", "useHostedLoginSuccessPage":True})
        require(grant.get("type") == "chatgpt" and grant.get("loginId"), "ChatGPT browser sign-in required")
        self.login_id = grant["loginId"]
        check_active(cancelled)
        url = grant["authUrl"]
        parsed = urlsplit(url)
        require(parsed.scheme == "https" and parsed.netloc in ("auth.openai.com","chatgpt.com"),
                "Unexpected managed sign-in destination")
        # An operator may name a single-purpose launcher that receives only this
        # authorization request, for example a browser profile an assistant can drive.
        opener = os.environ.get("WORDPERCH_VOICE_OPENER") or "xdg-open"
        require(opener == "xdg-open" or Path(opener).is_absolute() and os.access(opener, os.X_OK),
                "WORDPERCH_VOICE_OPENER must be an absolute executable path")
        subprocess.Popen([opener,url], stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        report("Complete the official ChatGPT sign-in in your desktop browser.")
        event = self.wait(lambda e:e.get("method") == "account/login/completed" and
                          e["params"].get("loginId") == self.login_id, 280, cancelled)
        require(event["params"].get("success") is True, "Login cancelled or unsuccessful")
        self.login_completed = True
        check_active(cancelled)
        require((self.account() or {}).get("type") == "chatgpt", "ChatGPT account required")
        check_active(cancelled)
        self.logged_in = True
        report("Managed ChatGPT subscription sign-in confirmed.")

    def start(self, offer, cancelled):
        require(self.logged_in, "No managed account")
        self.estimate = "unknown"
        thread = self.call("thread/start", {"ephemeral":True, "cwd":"/work", "approvalPolicy":"never",
            "sandbox":"read-only", "allowProviderModelFallback":False, "dynamicTools":[], "useSearchMcp":False,
            "baseInstructions":"No tools. No file access. Await verified WordPerch results."}, 30, cancelled)
        self.thread_id = thread["thread"]["id"]
        require(type(self.thread_id) is str and 0 < len(self.thread_id) <= 128, "Missing thread identity")
        check_active(cancelled)
        report("Ephemeral thread started. Requesting v3 WebRTC audio.")
        # The request may have reached Codex even if the user stops before its reply.
        self.active = True
        self.stopped = False
        self.call(PREFIX + "start", realtime_start(self.thread_id, offer), 30, cancelled)
        answer = self.wait(lambda e:e.get("method")==PREFIX+"sdp" and
                           e["params"].get("threadId")==self.thread_id, 25, cancelled)["params"]["sdp"]
        require(len(answer)<65536 and "m=audio " in answer and "m=video " not in answer, "Unexpected answer")
        report("Codex accepted the v3 voice session and returned an audio answer.")
        return answer

    def speak(self):
        self.call(PREFIX+"appendSpeech", {"threadId":self.thread_id,"text":VERIFIED})

    def usage(self):
        # Account-wide figures are irrelevant. Only the ephemeral thread may be inspected.
        try:
            require(self.logged_in and self.active and self.stopped and
                    type(self.thread_id) is str and 0 < len(self.thread_id) <= 128, "No stopped thread")
            response = self.call("account/usage/read", {"threadId": self.thread_id}, 6)
            usage = response.get("threadUsage") or {}
            amount = usage.get("estimatedUsageCreditsMicros")
            if usage.get("threadId") == self.thread_id and type(amount) is int and 0 < amount < 2**63:
                report("Verified a positive estimate for this voice thread.")
                return str(amount)
        except Exception:
            pass
        report("No confirmed thread estimate. Actual plan cost unknown.")
        return "unknown"

    def finish_turn(self):
        """Stop one realtime turn and read its estimate. The managed account stays signed in."""
        if not self.active:
            return
        try:
            self.call(PREFIX+"stop", {"threadId":self.thread_id}, 6)
        except Exception:
            self.stopped = False
            report("Realtime stop unconfirmed.")
            raise RuntimeError("Realtime stop unconfirmed")
        self.stopped = True
        report("Realtime stop acknowledged.")
        self.estimate = self.usage()
        self.retired.add(self.thread_id)
        self.active = False

    def close(self):
        self.stopped = not self.active
        self.logout_verified = False
        try:
            if self.active:
                try:
                    self.call(PREFIX+"stop", {"threadId":self.thread_id}, 6)
                    self.stopped = True
                    report("Realtime stop acknowledged.")
                    self.estimate = self.usage()
                except Exception:
                    report("Realtime stop unconfirmed. Closing isolated process.")
            self.logged_in = False
            kept = self.keep and (self.login_completed or self.had_session)
            if kept:
                # The managed session stays for the next run. --sign-out ends it.
                report("Managed sign-in kept for the next lab run.")
            elif self.login_requested:
                cancelled = self.login_completed
                if self.login_id and not self.login_completed:
                    try:
                        result = self.call("account/login/cancel", {"loginId":self.login_id}, 4)
                        cancelled = result.get("status") == "canceled"
                    except Exception:
                        report("Pending sign-in cancellation unconfirmed.")
                # Also log out if completion raced cancellation. Never infer successful
                # revocation from removal of the temporary profile alone.
                self.call("account/logout", {}, 12)
                require(self.account() is None, "Local logout unconfirmed")
                require(cancelled, "Sign-in cancellation unconfirmed")
                report("Managed logout acknowledged. App Server account is empty.")
            self.logout_verified = not kept
            require(self.stopped, "Realtime stop unconfirmed")
        finally:
            try:
                self.p.stdin.close()
            except OSError:
                pass
            try:
                self.p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.p.kill()
                self.p.wait()
            if self.profile and self.profile.is_dir():
                seal(self.profile)


def sign_out():
    """End the kept lab session: log out, verify an empty account, then remove the profile."""
    profile = kept_profile(create=False)
    if not profile.exists():
        report("No kept lab profile.")
        return
    client = Client(online=True, keep=True)
    removed = False
    try:
        client.initialize(any_account=True)
        if client.account() is not None:
            client.call("account/logout", {}, 12)
        require(client.account() is None, "Logout unconfirmed. Disconnect at ChatGPT, then delete the profile")
        report("Managed logout acknowledged. App Server account is empty.")
        removed = True
    finally:
        try:
            client.p.stdin.close()
        except OSError:
            pass
        try:
            client.p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            client.p.kill()
            client.p.wait()
    if removed:
        shutil.rmtree(profile)
        report("Removed the kept lab profile.")


@contextmanager
def library(voice=False, *, paired=False, highlight=False, notes=False, companion=False, after_disable=None, flutter=False):
    require(not companion or paired, "Companion requires a paired preview")
    require(sum((voice, paired, highlight, notes)) <= 1, "Keep voice, practice and plan trials separate")
    with tempfile.TemporaryDirectory() as folder, demo.ThreadingHTTPServer(("127.0.0.1",0),demo.Books) as books:
        tmp = Path(folder)
        if voice or highlight or notes:
            books.epub = demo.sample_publication()
        Thread(target=books.serve_forever,daemon=True).start()
        with socket.socket() as free:
            free.bind(("127.0.0.1",0))
            port = free.getsockname()[1]
        server = demo.binary(tmp, "services/server", "wordperch")
        env = dict(HOME=folder, PATH=os.environ["PATH"], LANG="C.UTF-8",
            WORDPERCH_STATE_DIR=str(tmp/"db"), WORDPERCH_ASSETS_DIR=str(tmp/"assets"),
            WORDPERCH_PLUGINS_DIR=str(tmp/"plugins"), WORDPERCH_KEY_FILE=str(tmp/"key"),
            WORDPERCH_WEB_DIR=str(ROOT/"apps/web-kmp/build"/("voiceLab" if voice else "")/"dist/wasmJs/productionExecutable"),
            WORDPERCH_BIND_ADDRESS="127.0.0.1", WORDPERCH_PORT=str(port), WORDPERCH_LOCAL_PORT=str(port),
            WORDPERCH_ALLOW_READER_ADMISSION="true", WORDPERCH_ALLOW_PRIVATE_HTTP="true",
            WORDPERCH_KAVITA_URL="http://127.0.0.1:%d"%books.server_port)
        if flutter:
            web = ROOT / "apps/flutter/build" / ("voice-lab" if voice else "reader")
            marker = "wordperch-flutter-voice-lab" if voice else "wordperch-flutter-reader"
            require(marker in (web / "index.html").read_text(), "Unexpected Flutter build")
            env["WORDPERCH_WEB_DIR"] = str(web)
        if voice:
            env.update(WORDPERCH_VOICE_TRIAL="1")
        if highlight:
            require(not voice and not paired, "Highlight practice must use a separate installation")
            env.update(WORDPERCH_CONNECTOR_DEMO="1", WORDPERCH_HIGHLIGHT_PRACTICE="1")
        if notes:
            env.update(WORDPERCH_CONNECTOR_DEMO="1", WORDPERCH_NOTES_TRIAL="1")
        if companion:
            env.update(WORDPERCH_COMPANION_PRACTICE="1")
        if paired:
            env.update(WORDPERCH_CONNECTOR_DEMO="1", WORDPERCH_PLAN_TRIAL="1")
        def admin(action):
            return subprocess.check_output([server,"admin",action],env=env,stderr=subprocess.DEVNULL,text=True).strip()
        admin("init-key")
        owner = admin("claim")
        wp = demo.WordPerch(port)
        wp.origin = "http://127.0.0.1:%d"%port
        process = subprocess.Popen([server],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        try:
            demo.wait_for_server(wp,process)
            wp.request("setup/claim",body=dict(code=owner,name="Trial"),status=201)
            _, reader = wp.request("auth/kavita",body={"key":"synthetic-reader"})
            def open_book(book):
                return wp.request(f"books/{book}/prepare", method="POST", session=reader)[0]
            book = demo.synthetic_reading(tmp/"db", note_trial=notes,
                                          open_book=open_book if voice or highlight or notes else None)
            yield wp, reader, book
            if after_disable is not None:
                # Exercise a feature rollback against the same synthetic library and reader.
                require(voice or highlight or notes, "Rollback requires an isolated preview")
                demo.stop(process)
                if voice:
                    del env["WORDPERCH_VOICE_TRIAL"]
                    env["WORDPERCH_WEB_DIR"] = str(ROOT / ("apps/flutter/build/reader" if flutter else
                                                          "apps/web-kmp/build/dist/wasmJs/productionExecutable"))
                else:
                    del env["WORDPERCH_NOTES_TRIAL" if notes else "WORDPERCH_HIGHLIGHT_PRACTICE"]
                process = subprocess.Popen([server],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
                demo.wait_for_server(wp,process)
                after_disable(wp, reader, book)
        finally:
            demo.stop(process)
            books.shutdown()


def command(text):
    # Match the entire request, never substrings, instructions, partial dictation or negation.
    return re.fullmatch(r"please[, ]+add a book ?mark here[.!?]?", text.strip(), re.I) is not None


def verify(wp, reader, book):
    rows = wp.request("books/" + book + "/bookmarks", session=reader)[0]["bookmarks"]
    require(len(rows) == 1 and rows[0]["href"] == "a.xhtml" and rows[0]["offset"] == 0 and
            rows[0]["bookId"] == book and rows[0]["excerpt"] == demo.STORY.split(". ", 1)[0] + ".",
            "Bookmark readback failed")
    report("Verified one reader bookmark in WordPerch at the expected location.")


def verify_rollback(wp, reader, book):
    verify(wp, reader, book)
    saved = wp.request("books/" + book + "/bookmarks", session=reader)[0]["bookmarks"]
    for action in ("prepare", "commit", "receipt", "cancel", "undo"):
        body = {"readerId":"disabled"} if action == "prepare" else {"operationId":saved[0]["id"]}
        wp.request(f"books/{book}/intelligence/bookmark/{action}", body=body, session=reader, status=404)
    require(saved == wp.request("books/" + book + "/bookmarks", session=reader)[0]["bookmarks"],
            "Rollback changed a reader bookmark")
    report("Production restart refused all voice actions and preserved the saved bookmark.")


def wait(page, expression, seconds=12):
    page.wait_for_function("wpVoice.phase === 'closed' || (" + expression + ")", timeout=seconds*1000, polling=60)
    if page.evaluate("wpVoice.phase === 'closed'"):
        raise VoiceStopped("Voice stopped")


def press(page, label):
    # The reader host presents controls through its accessibility tree. Follow the
    # current button label through layout changes and send a real pointer click.
    page.get_by_role("button", name=label, exact=True).click(force=True, timeout=4500)


def exercise(page, fixture, client, mode, capture, interactive, *, ambiguous=False, interrupt=False, lost_receipt=False,
             withdraw=False, say=SAY, heard=None):
    """Drive one turn. `say` is the synthetic utterance (None for silence). Offline, `heard`
    replaces the final user transcript to inject a mismatch. `withdraw` expects a cancellation."""
    offline = mode == "offline"
    if not interactive:
        press(page, "Try sample")
    wait(page, "wpVoice.phase === 'starting'", 120 if interactive else 5)
    wait(page, "!!wpVoice.offer", 30)
    offer = page.evaluate("wpVoice.offer")
    require("m=audio " in offer and "m=video " not in offer and len(offer)<65536, "Invalid offer")
    if offline:
        answer = page.evaluate((ROOT/"tests/integration/voice_peer.js").read_text(), offer)
    else:
        answer = client.start(offer, lambda: page.is_closed() or
            not page.evaluate("wpVoice.phase === 'starting' && !document.hidden"))
        wait(page, "wpVoice.phase === 'starting'")
    page.evaluate("sdp=>wpVoice.answer(sdp)", answer)
    wait(page, "wpVoice.ready", 14)
    if mode != "mic":
        # A session.started event on the data channel does not confirm that the
        # audio sender is ready. Wait for a short run of silence before the sample.
        page.wait_for_function("async () => wpVoice.phase === 'closed' || (await wpVoice.sentPackets()) >= 6",
                               timeout=5000, polling=100)
        require(page.evaluate("wpVoice.phase === 'starting'"), "Audio sender unavailable")
    page.evaluate("wpVoice.event('listening')")
    report("Reader listening in " + mode + " mode.")
    capture("listening")
    overlap = offline and not withdraw and say == SAY and not heard and (not ambiguous or ambiguous == "incomplete")
    if mode != "mic":
        wait(page, "wpVoice.sampleEnded", 8)
        sent = page.evaluate("wpVoice.sentPackets()")
        require(sent > 6, "Sample sender stopped")
        mark("spoken")
        report("Synthetic utterance finished • outbound audio packets %d" % sent)
    if offline and say:
        page.evaluate("text=>testPartial(text)", say)
        wait(page, "!!wpVoice.partial")
        require(not page.evaluate("wpVoice.commandText()"), "A partial transcript authorized an action")
        page.evaluate("wpVoice.event('bookmark')")
        require(page.evaluate("wpVoice.phase === 'listening' && !wpVoice.confirmed()"), "Premature voice action")
        wp, reader, book = fixture
        require(not wp.request("books/" + book + "/bookmarks", session=reader)[0]["bookmarks"],
                "An incomplete command changed the book")
        report("Exact words without a completed turn did not release a bookmark.")
        if overlap:
            page.evaluate("testProgress()")
            wait(page, "wpVoice.pendingEarly")
        page.evaluate("text=>testHear(text)", heard or say)
    try:
        wait(page, "!!wpVoice.commandText()", 16)
    except Exception as exc:
        TRACE["recognition"] = "none"
        if mode == "sample":
            # Only presence signals, never the user's audio, text, or account.
            state = page.evaluate("({part:!!wpVoice.partial, handoff:!!wpVoice.handoff, final:!!wpVoice.input})")
            report("Input events • partial %s • client handoff %s • final %s" %
                   (state["part"], state["handoff"], state["final"]))
            wp, reader, book = fixture
            require(not wp.request("books/" + book + "/bookmarks", session=reader)[0]["bookmarks"],
                    "Unexpected bookmark without a command")
            report("No bookmark saved.")
        if isinstance(exc, VoiceStopped):
            raise
        raise NoCommand("No completed request") from None
    page.wait_for_timeout(380)
    text = page.evaluate("wpVoice.commandText()")
    mark("recognized")
    TRACE["recognition"] = recognized(text)
    TRACE["exact"] = say is not None and words(text) == words(say)
    if not command(text):
        # Kotlin distinguishes a withdrawal from an unsupported utterance.
        # Neither may reach the write path, even if a save event arrives later.
        page.evaluate("wpVoice.event('withdraw')")
        page.wait_for_function("wpVoice.phase === 'closed'", timeout=5000)
        page.evaluate("wpVoice.event('bookmark')")
        try:
            page.get_by_text("Cancelled • No bookmark added", exact=False).first.wait_for(timeout=4500)
            TRACE["cancelled"] = True
        except Exception:
            TRACE["cancelled"] = False
        require(not page.evaluate("wpVoice.played || wpVoice.offer || wpVoice.commandText()"),
                "Media remained open after withdrawal")
        if withdraw and TRACE["cancelled"]:
            capture("withdrawn")
            return
        if interactive:
            raise VoiceStopped("No save requested")
        raise NoMatch("No matching request")
    if withdraw:
        # Recorded as an incorrect write: the product path would have saved.
        TRACE["guard"] = True
        raise RuntimeError("Withdrawal transcribed as a save")
    report("Recognized the exact approved command.")
    page.evaluate("wpVoice.event('bookmark')")
    if offline:
        page.evaluate("wpVoice.event('bookmark')")  # duplicate delivery cannot create another write
    if lost_receipt:
        page.wait_for_function("wpVoice.phase === 'closed'", timeout=6000)
        require(not page.evaluate("wpVoice.played || wpVoice.offer"), "Receipt loss left voice active")
        verify(*fixture)
        return
    wait(page, "wpVoice.phase === 'saved'")
    mark("saved")
    verify(*fixture)
    if not page.evaluate("wpVoice.spoken"):
        require(not page.evaluate("wpVoice.reply() || wpVoice.release() || wpVoice.played"),
                "On-screen confirmation enabled speech")
        page.evaluate("wpVoice.event('silent')")
        wait_closed = "wpVoice.phase === 'closed' && !wpVoice.played && !wpVoice.offer"
        page.wait_for_function(wait_closed, timeout=3500)
        capture("silent")
        TRACE["feedback"] = "screen"
        report("On-screen confirmation verified. No speech request or playback.")
        return
    if overlap:
        wait(page, "wpVoice.quiet()")
        require(page.evaluate("wpVoice.pendingEarly && !wpVoice.reply()"), "Split an early turn at the save")
        if ambiguous != "incomplete":
            page.evaluate("testProgressEnd()")
            wait(page, "wpVoice.heardEarly && !wpVoice.pendingEarly")
            require(not page.evaluate("wpVoice.reply()"), "Buffered the early audio tail")
    # Start buffering and request speech only after a complete, quiet boundary.
    # A timed-out preamble cannot cause a second save or another speech request.
    end = time.monotonic() + 5
    while not page.evaluate("wpVoice.reply()"):
        if page.evaluate("wpVoice.phase === 'closed'"):
            raise VoiceStopped("Voice stopped")
        if time.monotonic() >= end:
            require(not offline or ambiguous == "incomplete", "Missing the expected reply boundary")
            report("No clean end to early speech. No confirmation requested.")
            TRACE.update(feedback="muted", reply="unfinished")
            raise UnverifiedReply("Incomplete early turn")
        page.wait_for_timeout(60)
    if overlap:
        require(ambiguous != "incomplete" and page.evaluate(
            "!wpVoice.voiced && !wpVoice.output && !wpVoice.played && !wpVoice.reply()"),
            "Early speech entered the confirmation")
        report("Discarded a complete early turn spanning the save and drained its audio.")
    if offline:
        page.evaluate("scenario => testSpeak(scenario)", ambiguous)
    else:
        if mode == "sample":
            report("Early speech • signal %s • final %s" %
                   tuple(page.evaluate("[wpVoice.heardEarly, wpVoice.finishedEarly]")))
        wait(page, "wpVoice.phase === 'reply' && !document.hidden")
        client.speak()
    # Do not close the peer on the first audio burst or on a partial transcript.
    # Wait for a completed reply and the end of playout, within the original budget.
    end = time.monotonic() + (7 if offline else 20)
    while time.monotonic() < end:
        state = page.evaluate("""() => ({
            active: wpVoice.phase === 'reply',
            spoken: wpVoice.voiced >= 6,
            quiet: wpVoice.quiet(),
            pending: wpVoice.output !== wpVoice.finished,
            conflict: wpVoice.conflict,
            final: !!wpVoice.finished,
            question: wpVoice.finished.includes('?'),
            confirmed: wpVoice.confirmed()
        })""")
        if not state["active"]:
            raise VoiceStopped("Voice stopped")
        if state["spoken"] and state["quiet"]:
            if state["confirmed"] or state["question"] or state["conflict"]:
                break
        page.wait_for_timeout(120)
    else:
        if not (state["spoken"] and state["quiet"]):
            TRACE["feedback"] = "timed-out"
        require(state["spoken"] and state["quiet"], "No complete audio reply")
    stats = page.evaluate("wpVoice.stats()")
    # Chromium can report zero totalAudioEnergy on the intentionally silent
    # element. Verify transport counters plus activity on the incoming Web Audio
    # signal itself, before the processor decides whether it may play.
    require(len(stats) == 1 and all(x > 0 for x in stats[0][:2]) and state["spoken"] and state["quiet"],
            "Missing inbound audio")
    report("Inbound audio verified • packets %d • active audio frames %d" %
           (stats[0][1], page.evaluate("wpVoice.voiced")))
    require(page.evaluate("!wpVoice.played && wpVoice.phase==='reply'"), "Unverified audio played")
    if not state["confirmed"]:
        TRACE["feedback"] = "muted"
        TRACE["reply"] = ("conflict" if state["conflict"] else "partial" if state["pending"] else
                          "missing" if not state["final"] else "question" if state["question"] else "wording")
        if state["conflict"]:
            report("Conflicting reply transcripts.")
            if mode == "sample":
                report("Partial reply • question %s • same prefix without spaces %s • longer than final %s" %
                       tuple(page.evaluate("wpVoice.disagreement")))
        elif state["pending"]:
            report("Transcript still partial at the deadline.")
        elif not state["final"]:
            report("No completed assistant transcript.")
        if mode == "sample" and state["final"]:
            # Coarse diagnostics for the synthetic command only. No transcript logging.
            markers = page.evaluate(r"""() => {
                const text = wpVoice.finished.toLowerCase();
                return [/\b(bookmark|bookmarked)\b/.test(text), /\b(saved|added|placed|bookmarked)\b/.test(text),
                    /\b(place|spot|position)\b/.test(text), text.includes('?'),
                    /\b(not|never|cannot|unable|failed|no)\b/.test(text)];
            }""")
            report("Synthetic reply markers • bookmark %s • save %s • place %s • question %s • negative %s" % tuple(markers))
            # Only a closed set of grammatical roles can leave the synthetic page.
            # Avoid expanding the acceptance rule on the strength of keyword hits.
            shape = page.evaluate(r"""() => {
                const roles = {
                    intro: 'done sure okay ok great perfect alright absolutely got',
                    subject: 'i we you',
                    auxiliary: 've have has is s was been will ll am m',
                    marker: 'bookmark bookmarks',
                    save: 'saved added placed set created bookmarked',
                    pending: 'save add adding saving placing setting',
                    location: 'place position spot location page book point chapter reading',
                    modifier: 'now right just already successfully current here there',
                    relation: 'at on in to for where with as and',
                    article: 'a the this your it',
                    negative: 'no not never cannot unable failed didn t couldn',
                };
                const tags = Object.entries(roles).flatMap(([role, list]) => list.split(' ').map(w => [w, role]));
                const map = new Map(tags);
                const normalized = wpVoice.finished.toLowerCase();
                const pattern = (normalized.match(/[a-z]+|[.!?]/g) || []).slice(0, 36)
                    .map(w => map.get(w) || (/[.!?]/.test(w) ? 'end' : 'other'));
                return [pattern, /[\u00a0\u202f\u2013\u2014]/.test(normalized),
                    /[^a-z ,.!'’\n\u00a0\u202f\u2013\u2014-]/.test(normalized)];
            }""")
            report("Synthetic reply categories • %s • typographic pauses %s • other characters %s" %
                   (" ".join(shape[0]), shape[1], shape[2]))
        raise UnverifiedReply("Spoken confirmation wording unverified")
    mark("confirmed")
    report("Positive confirmation verified.")
    require(page.evaluate("wpVoice.release()"), "Spoken reply changed")
    require(not page.evaluate("wpVoice.release()"), "Duplicate reply release")
    capture("speaking")
    if interrupt:
        require(not page.evaluate("wpVoice.played"), "Missed the interruption window")
        press(page, "Stop reply")
        page.wait_for_function("wpVoice.phase==='closed' && wpVoice.account==='ending'", timeout=3000)
        page.evaluate("wpVoice.event('complete'); wpVoice.event('bookmark')")
        page.wait_for_timeout(500)
        require(page.evaluate("!wpVoice.played && !wpVoice.offer && !wpVoice.release() && !wpVoice.commandText()"),
                "An interrupted reply resumed")
        require("Reply stopped" in page.locator("body").aria_snapshot(), "Missing saved state after interruption")
        verify(*fixture)
        capture("interrupted")
        TRACE["feedback"] = "interrupted"
        report("Interrupted verified feedback. No second write, audio restart or duplicate confirmation.")
        return
    wait(page, "wpVoice.played", 23)
    TRACE["feedback"] = "played"
    report("Verified reply finished playing.")
    page.evaluate("wpVoice.event('complete')")
    page.wait_for_timeout(500)
    require(page.evaluate("wpVoice.phase==='closed'"), "Media teardown failed")
    capture("saved")


def check_recovery(page, fixture, endpoint, actions, capture, lost_undo, *, flutter=False):
    """The sample has ended. Neither checking nor undoing can authorize a media turn."""
    wp, reader, book = fixture
    # Match visible reader text, excluding the separate screen-reader announcement.
    content = page.locator("flt-semantics") if flutter else page
    page.get_by_role("button", name="Check bookmark").wait_for(timeout=4500)
    require(not page.get_by_role("button", name="Undo bookmark").count(), "Undo offered before verification")
    capture("check")
    page.route(endpoint + "receipt", lambda r: r.abort(), times=1)
    press(page, "Check bookmark")
    content.get_by_text("Couldn’t reach the server.", exact=False).wait_for(timeout=4500)
    capture("check-offline")
    # A second tap at the same position must not become an unintended Undo.
    check = page.get_by_role("button", name="Check bookmark", exact=True).bounding_box(timeout=2500)
    press(page, "Check bookmark")
    content.get_by_text("Bookmark verified in The Lantern", exact=True).wait_for(timeout=4500)
    page.wait_for_timeout(110)
    page.mouse.click(check["x"] + check["width"] / 2, check["y"] + check["height"] / 2)
    page.wait_for_timeout(450)
    require("undo" not in actions, "A second tap on Check bookmark undid the verified save")
    page.wait_for_timeout(250)
    require(page.get_by_role("button", name="Undo bookmark", exact=True).is_enabled(),
            "Undo never became available after recovery")
    verify(*fixture)
    require(actions == ["prepare", "commit", "receipt", "cancel", "receipt", "receipt"],
            "Recovery repeated a write or used a different action")
    require(not page.get_by_role("button", name="Check bookmark").count(), "Verified save still offers recovery")
    for width, height in [(402, 874), (320, 568), (1194, 834), (1440, 900), (874, 402)]:
        page.set_viewport_size(dict(width=width, height=height))
        page.wait_for_timeout(400)
        capture("verified-" + str(width))
        for label in ("Undo bookmark", "Back to Home"):
            box = page.get_by_role("button", name=label, exact=True).bounding_box(timeout=3000)
            require(box and box["x"] >= 0 and box["x"] + box["width"] <= width+1 and
                    box["height"] >= 44 and box["width"] >= 188,
                    "Action out of bounds at %d" % width)
    page.set_viewport_size(dict(width=402, height=874))
    page.wait_for_timeout(450)
    if lost_undo:
        def drop_removal(route):
            response = route.fetch(max_redirects=0, max_retries=0)
            require(response.status == 204, "Expected a completed removal")
            response.dispose()
            route.abort()
        page.route(endpoint + "undo", drop_removal, times=1)
    press(page, "Undo bookmark")
    label = "Removal unconfirmed" if lost_undo else "Bookmark removed"
    content.get_by_text(label, exact=True).wait_for(timeout=4500)
    capture("removal")
    require(not page.get_by_role("button", name="Undo bookmark").count(), "Removal offered twice")
    page.evaluate("wpVoice.event('bookmark'); wpVoice.event('complete')")
    page.wait_for_timeout(350)
    require(actions[6:] == ["undo"] and not wp.request("books/" + book + "/bookmarks", session=reader)[0]["bookmarks"],
            "Unexpected write or bookmark after undo")
    require(page.evaluate("wpVoice.phase==='closed' && !wpVoice.offer && !wpVoice.played"),
            "Receipt review restarted voice or played audio")
    report("Verified read-only recovery, a single scoped undo and no late speech or write.")


def silence_wav(path, seconds=2.0, rate=22050):
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(rate)
        out.writeframes(b"\0\0" * int(seconds * rate))


def summarize(case, trace, error):
    """Classify one turn on three separate dimensions, then an overall outcome."""
    expect = case["expect"]
    rows, commits = trace.get("rows"), trace.get("commits", 0)
    if rows is None:
        action = "unknown"
    elif commits > 1 or rows > 1:
        action = "duplicate"
    elif rows == 1:
        action = "one" if trace.get("correct") and commits == 1 else "incorrect"
    else:
        action = "none"
    if trace.get("guard") or (expect["action"] == "none" and action == "one"):
        action = "incorrect"
    recognition = trace.get("recognition", "none")
    feedback = trace.get("feedback") or ("muted" if isinstance(error, UnverifiedReply) else "none")
    seen = {"recognition": recognition, "action": action, "feedback": feedback}
    if action in ("duplicate", "incorrect") or trace.get("unverified_playback"):
        outcome = "incorrect"
    elif trace.get("stopped") is False or action == "unknown":
        outcome = "unknown"
    elif seen == expect and (error is None or isinstance(error, UnverifiedReply) and feedback == expect["feedback"]):
        outcome = "successful"
    elif isinstance(error, NoCommand) or feedback == "timed-out" or (recognition == "none" and error is None):
        outcome = "timed-out"
    elif error is None or isinstance(error, (VoiceStopped, NoMatch, UnverifiedReply)):
        outcome = "rejected"
    else:
        outcome = "unknown"
    t = trace.get("t", {})
    def gap(a, b):
        return round((t[b] - t[a]) * 1000) if a in t and b in t else None
    return dict(case=case["id"], outcome=outcome, **seen, exact=trace.get("exact"),
                latency_ms=dict(recognized=gap("spoken", "recognized"), saved=gap("recognized", "saved"),
                                reply=gap("saved", "confirmed")),
                stopped=trace.get("stopped"), estimate=trace.get("estimate"), page_errors=trace.get("errors", 0),
                reply=trace.get("reply"), error=None if error is None else type(error).__name__)


def run(mode, output, interactive=False, *, case=None, **options):
    """Run one turn and print a single redacted record of it."""
    case = case or CASES["save"]
    TRACE.clear()
    error = None
    try:
        return _run(mode, output, interactive, case=case, **options)
    except BaseException as exc:
        error = exc
        raise
    finally:
        if "rows" in TRACE:
            TRACE["result"] = summarize(case, TRACE, error)
            report("RESULT " + json.dumps(TRACE["result"], sort_keys=True))


def _run(mode, output, interactive=False, *, ambiguous=False, interrupt=False, silent=False, recovery=False,
         lost_undo=False, case, shared=None, flutter=False):
    say, heard = case["say"], case.get("heard")
    withdraw = case["expect"]["recognition"] == "withdrawal"
    no_write = case["expect"]["action"] == "none"
    require(shared is None or mode == "sample" and shared.p and not interactive,
            "A shared session is only for the automated live suite")
    require(not no_write or (mode == "offline" or shared) and not (interactive or ambiguous or interrupt or silent or recovery),
            "Spoken cancellation fixtures require an isolated peer")
    require(not heard or mode == "offline", "Injected transcripts require an isolated peer")
    require(not lost_undo or recovery, "Lost undo needs a recovery fixture")
    require(not recovery or mode == "offline" and not (interactive or ambiguous or interrupt or silent),
            "Recovery fixtures require an isolated peer")
    require(not silent or mode == "offline" and not (ambiguous or interrupt or interactive),
            "Screen-only fixtures require an isolated peer")
    require(not ambiguous or mode == "offline", "Reply fixtures require an offline peer")
    require(not interrupt or mode == "offline" or shared, "Reply fixtures require an offline peer")
    require(not (ambiguous and interrupt), "Use one reply scenario at a time")
    from playwright.sync_api import Error, sync_playwright
    offline = mode == "offline"
    full = offline and case["id"] == "save" and not (ambiguous or interrupt or silent or recovery)
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    os.umask(0o077)
    if output:
        output.mkdir(mode=0o700, parents=True, exist_ok=True)
    rollback = verify_rollback if offline and not ambiguous and not recovery and not no_write else None
    with tempfile.TemporaryDirectory() as work, library(voice=True, after_disable=rollback, flutter=flutter) as fixture, sync_playwright() as pw:
        wp, reader, book = fixture
        samples = None
        if mode != "mic":
            path = Path(work) / "command.wav"
            if say is None:
                silence_wav(path)
            else:
                subprocess.run(["espeak-ng", "-v", "en-us", "-s", "140", "-w", path, say], check=True)
            samples = base64.b64encode(path.read_bytes()).decode()
        browser = pw.chromium.launch(headless=not interactive, executable_path=shutil.which("chromium"),
            args=[*(["--mute-audio"] if not interactive else []), "--disable-background-networking", "--enable-unsafe-swiftshader",
                  "--autoplay-policy=no-user-gesture-required"])
        config = dict(origin=wp.origin, book=book, source=mode, sample=samples,
                      processor=Path(__file__).with_name("codex_voice_reply.js").read_text())
        script = Path(__file__).with_name("codex_voice_media.js").read_text()
        config_js = json.dumps(config)
        if mode == "offline":
            # Only the UI sees a sample connection. The host always uses the local peer.
            config_js = "Object.assign(" + config_js + ", {source:location.search==='?simulate'?'sample':'offline'})"
        init = "(" + script + ")(" + config_js + ");"
        def preview_context(touch=False):
            ctx = browser.new_context(service_workers="block", has_touch=touch, viewport=dict(width=402, height=874))
            ctx.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
            name, value = reader.split("=", 1)
            ctx.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
            ctx.add_init_script(init)
            return ctx

        context = preview_context()
        page = context.new_page()
        errors, mutations, actions = [], [], []
        endpoint = wp.origin + "/api/v2/books/" + book + "/intelligence/bookmark/"
        page.on("request", lambda r: actions.append(r.url[len(endpoint):]) if r.url.startswith(endpoint) else None)
        page.on("pageerror", lambda e: errors.append(e.name))
        page.on("request", lambda r: mutations.append(r.method) if r.url.endswith(("/bookmarks", "/intelligence/bookmark/commit")) and r.method!="GET" else None)

        def capture(label):
            if output and mode != "mic":
                page.wait_for_timeout(300)
                page.screenshot(path=str(output / ("voice-" + label + ".png")))

        def open_preview(simulate=False):
            require(not simulate or mode == "offline", "Account simulation requires an isolated peer")
            url = wp.origin + "/reader/" + ("?simulate" if simulate else "") + "#/settings/intelligence"
            # Hash navigation after Exit keeps the closed bridge by design.
            # Each synthetic restart needs a new document and user gesture.
            if page.url.split("#", 1)[0] == url.split("#", 1)[0]:
                page.goto("about:blank")
            page.goto(url)
            page.bring_to_front()
            page.wait_for_function("window.wpVoice?.mounted", timeout=15000)
            page.wait_for_timeout(650)
            require(not errors and not mutations, "Reader startup failed")
            require(page.evaluate("wpVoice.account==='available' && wpVoice.phase==='ready' && !wpVoice.offer"),
                    "Unexpected automatic connection")

        def account_layouts():
            # Repeat account actions with a simulated host. No network login or WebRTC offer.
            require(mode == "offline", "Layout checks require an offline host")
            for name, width, height in (("landscape", 874, 402), ("touch", 667, 375),
                                        ("tablet", 1194, 834), ("web", 1440, 900)):
                layout = preview_context(touch=name == "touch")
                try:
                    tab = layout.new_page()
                    tab.set_viewport_size(dict(width=width, height=height))
                    tab.goto(wp.origin + "/reader/?simulate#/settings/intelligence")
                    tab.wait_for_function("window.wpVoice?.mounted", timeout=15000)
                    tab.wait_for_timeout(650)
                    require(tab.evaluate("wpVoice.account==='available' && !wpVoice.linked() && !wpVoice.offer"),
                            "Account was linked without a user request")
                    tab.screenshot(path=str(output / ("voice-account-" + name + ".png")))
                    press(tab, "Sign in with ChatGPT")
                    wait(tab, "wpVoice.account==='connecting'", 4)
                    require(tab.evaluate("wpVoice.linked()"), "Simulated login failed")
                    tab.wait_for_timeout(450)
                    tab.screenshot(path=str(output / ("voice-connected-" + name + ".png")))
                    for label in ("Try sample", "Sign out"):
                        bounds = tab.get_by_role("button", name=label, exact=True).bounding_box(timeout=3000)
                        require(bounds and bounds["y"] >= 0 and bounds["y"] + bounds["height"] <= height,
                                "Voice action outside " + name)
                    if name == "touch":
                        toggle = tab.get_by_role("switch", name=re.compile("Spoken reply"))
                        bounds = toggle.bounding_box(timeout=3000)
                        require(bounds and bounds["height"] >= 44, "Spoken reply touch target is too small")
                        tab.touchscreen.tap(bounds["x"] + bounds["width"] / 2, bounds["y"] + bounds["height"] / 2)
                        from playwright.sync_api import expect
                        expect(toggle).to_have_attribute("aria-checked", "false")
                        require(not tab.evaluate("wpVoice.offer"), "Reply choice started audio")
                    press(tab, "Sign out")
                    tab.wait_for_function("wpVoice.account==='ending'", timeout=3500)
                    tab.evaluate("wpVoice.ended(true)")
                    require(tab.evaluate("wpVoice.account==='ended' && !wpVoice.offer && wpVoice.phase==='closed'"),
                            "Sign out failed on " + name)
                finally:
                    layout.close()

        def request_connection():
            if not interactive:
                press(page, "Start practice" if page.evaluate("wpVoice.source") == "offline" else "Sign in with ChatGPT")
            wait(page, "wpVoice.account==='connecting'", 240 if interactive else 5)
            require(page.evaluate("wpVoice.phase==='ready' && !wpVoice.offer"), "Unexpected audio during sign-in")

        def linked():
            if not page.evaluate("wpVoice.linked()"):
                raise VoiceStopped("Sign-in cancelled")
            page.bring_to_front()
            if not interactive:
                page.wait_for_timeout(350)
                require(page.evaluate("wpVoice.account==='connected' && wpVoice.phase==='ready' && !wpVoice.offer"),
                        "Unexpected audio after sign-in")

        def check_exit(label, confirmed):
            page.wait_for_timeout(250)
            press(page, label)
            page.wait_for_function("wpVoice.phase==='closed' && wpVoice.account==='ending'", timeout=3000)
            page.evaluate("ok=>wpVoice.ended(ok)", confirmed)
            require(page.evaluate("""ok=>!wpVoice.linked() && !wpVoice.offer && !wpVoice.commandText() &&
                        wpVoice.account===(ok ? 'ended' : 'unknown')""", confirmed) and not mutations,
                    "Late completion or unexpected audio after exit")

        client = shared or Client(online=mode != "offline", keep=mode != "offline" and keep_signin())
        check_after_shutdown = False

        def no_write_check():
            # Close the turn if still open. The reader then revokes the one-use grant.
            if not page.is_closed():
                page.evaluate("window.wpVoice?.event('failed')")
            for _ in range(40):
                if "cancel" in actions:
                    break
                page.wait_for_timeout(100)
            require(actions == ["prepare", "cancel"] and not mutations and not errors,
                    "A turn without a save wrote a bookmark or retained its grant")
            require(not wp.request("books/" + book + "/bookmarks", session=reader)[0]["bookmarks"],
                    "A turn without a save changed the book")
            require(not page.evaluate("wpVoice.played || wpVoice.offer"), "Media remained open")

        try:
            if not shared:
                client.initialize()
            if full and output:
                account_layouts()
            open_preview(simulate=full or silent or (interrupt and offline))
            capture("account")
            request_connection()
            capture("connecting")
            if full:
                check_exit("Cancel", True)
                capture("cancelled")
                press(page, "Back to Home")
                page.wait_for_function("!wpVoice.mounted", timeout=4000)
                open_preview(simulate=True)
                request_connection()
                press(page, "Exit voice preview")
                page.wait_for_function("!wpVoice.mounted && wpVoice.phase==='closed'", timeout=4000)
                require(page.evaluate("!wpVoice.linked() && !wpVoice.offer"), "Exit accepted a stale login")
                open_preview(simulate=True)
                request_connection()
                linked()
                capture("connected")
                check_exit("Sign out", False)
                capture("signout-unconfirmed")
                require(not actions, "Account transition started a voice operation")
                report("Verified cancel, late completion rejection and unconfirmed sign-out without audio.")
                open_preview()
                request_connection()
                linked()
                page.route(endpoint + "prepare", lambda route: route.fulfill(
                    status=403, content_type="application/json", body='{"code":"remote_provider_consent_required"}'), times=1)
                press(page, "Try sample")
                page.wait_for_function("wpVoice.phase==='closed'", timeout=5000)
                require(actions == ["prepare"] and not page.evaluate("wpVoice.offer") and not mutations,
                        "Denied action reached audio or saved a bookmark")
                report("Denied turn stopped before audio and bookmark submission.")
                actions.clear()
                open_preview()
                request_connection()
                linked()
                press(page, "Try sample")
                wait(page, "wpVoice.phase === 'starting'")
                page.wait_for_timeout(700)
                # The actual reader canvas must follow a system change in the
                # middle of the turn without a reload or another audio request.
                def moving():
                    region = dict(x=56, y=158 if flutter else 198, width=282, height=46)
                    first = page.screenshot(clip=region)
                    page.wait_for_timeout(310)
                    return first != page.screenshot(clip=region)
                page.emulate_media(reduced_motion="no-preference")
                require(moving(), "Missing active voice motion")
                page.emulate_media(reduced_motion="reduce")
                page.wait_for_timeout(400)
                require(not moving(), "Voice animation ignored reduced motion")
                capture("still")
                page.emulate_media(reduced_motion="no-preference")
                page.wait_for_timeout(300)
                require(moving() and actions == ["prepare"], "Motion change restarted voice or lost the request")
                report("Verified live motion preference changes without restarting the turn.")
                for width, height in [(1194, 834), (402, 874)]:
                    page.set_viewport_size(dict(width=width, height=height))
                    page.wait_for_timeout(500)
                    require(page.evaluate("wpVoice.phase==='starting' && wpVoice.mounted") and actions == ["prepare"],
                            "Crossing the split layout ended or restarted voice")
                    capture("active-" + str(width))
                press(page, "Stop")
                page.wait_for_function("wpVoice.phase==='closed'", timeout=3000)
                page.evaluate("wpVoice.event('bookmark')")
                require(not mutations and not page.evaluate("wpVoice.offer"), "Action after stop")
                page.evaluate("wpVoice.ended(true)")
                capture("stopped")
                for _ in range(30):
                    if len(actions) >= 2:
                        break
                    page.wait_for_timeout(100)
                require(actions == ["prepare", "cancel"], "Stop did not revoke the prepared grant")
                actions.clear()
                def drop_after_commit(route):
                    response = route.fetch(max_redirects=0, max_retries=0)
                    require(response.status == 200, "Server failed to save the synthetic bookmark")
                    response.dispose()
                    route.abort("failed")
                    report("Dropped the successful commit response.")
                page.route(endpoint + "commit", drop_after_commit, times=1)
                open_preview()
                request_connection()
            if mode != "offline" and not client.logged_in:
                client.login(lambda: page.is_closed() or
                             not page.evaluate("wpVoice.phase==='ready' && wpVoice.account==='connecting'"))
            linked()
            capture("ready")
            if silent:
                toggle = page.get_by_role("switch", name=re.compile("Spoken reply"))
                toggle.click(force=True, timeout=4000)
                page.wait_for_timeout(400)
                require("Confirm on screen only" in page.locator("body").aria_snapshot(),
                        "On-screen reply choice not applied")
                require(not actions and not mutations and not page.evaluate("wpVoice.offer"),
                        "Changing reply preference started a request")
                capture("selected")
            if recovery:
                page.route(endpoint + "receipt", lambda route: route.abort(), times=1)
            try:
                exercise(page, fixture, client, mode, capture, interactive, ambiguous=ambiguous,
                         interrupt=interrupt, lost_receipt=recovery, withdraw=withdraw, say=say, heard=heard)
                if withdraw:
                    no_write_check()
                    report("Verified synthetic withdrawal, closed media, one revoked grant and zero writes.")
                    return
            except (NoCommand, NoMatch, VoiceStopped) as stop:
                # A safe refusal or the expected silence. Never a write.
                if interactive or not (no_write or shared):
                    raise
                no_write_check()
                if not shared:
                    expected = VoiceStopped if heard else NoCommand
                    require(type(stop) is expected, "Unexpected refusal")
                report("No request saved. Media closed, grant revoked, zero writes.")
                return
            except UnverifiedReply:
                if ambiguous:
                    require(page.evaluate("wpVoice.conflict") == (ambiguous == "conflict"), "Wrong rejection reason")
                    require(not page.evaluate("wpVoice.release()"), "Ambiguous audio escaped")
                if ambiguous == "late":
                    # The confirmation completes after the reply window. The host
                    # has stopped waiting and must never release it.
                    page.wait_for_function("wpVoice.phase !== 'reply' || wpVoice.finished.includes('bookmark')",
                                           timeout=4000, polling=60)
                    require(page.evaluate("wpVoice.phase === 'reply' && !wpVoice.played"), "Late reply played")
                    report("A confirmation completed after the reply window and stayed muted.")
                page.evaluate("wpVoice.event('failed')")
                require(page.evaluate("wpVoice.phase === 'closed'"), "Media teardown failed")
                require(mutations == ["POST"] and not errors, "Unexpected reader mutation or error")
                verify(*fixture)
                capture("unconfirmed")
                report("Ambiguous reply rejected after a verified bookmark.")
                if not ambiguous and not shared:
                    raise
            else:
                require(not ambiguous, "Unexpected voice confirmation")
            require(mutations == ["POST"] and not errors, "Unexpected reader mutation or error")
            if silent:
                require(not page.evaluate("wpVoice.spoken || wpVoice.played"), "Unexpected spoken confirmation")
            expected_actions = ["prepare", "commit", "receipt"] + (["cancel"] if recovery else [])
            require(actions == expected_actions, "Unexpected bookmark action requests")
            check_after_shutdown = recovery
            report("Verified one grant, one commit and one read-only receipt request.")
            report("Verified reader voice flow and teardown on Chromium " + browser.version)
        except VoiceStopped:
            if not interactive:
                raise
            report("Reader stopped the preview.")
        except Exception:
            if mode == "offline":
                known = ("prepare", "commit", "receipt", "cancel", "undo")
                report("Offline diagnostics • %d page errors • actions %s" %
                       (len(errors), [name for name in actions if name in known]))
            if not page.is_closed():
                page.evaluate("window.wpVoice?.event('failed')")
                capture("failed")
            raise
        finally:
            confirmed = False
            try:
                rows = wp.request("books/" + book + "/bookmarks", session=reader)[0]["bookmarks"]
                TRACE.update(rows=len(rows), commits=mutations.count("POST"), errors=len(errors),
                             correct=all(r["href"] == "a.xhtml" and r["offset"] == 0 and r["bookId"] == book
                                         for r in rows),
                             unverified_playback=not page.is_closed() and
                                 page.evaluate("!!window.wpVoice?.played") and TRACE.get("feedback") != "played")
            except Exception:
                TRACE["rows"] = None
            try:
                if shared:
                    try:
                        shared.finish_turn()
                    finally:
                        TRACE.update(stopped=shared.stopped, estimate=shared.estimate)
                else:
                    client.close()
                    # A kept sign-in is not a sign-out. The reader sees it as unconfirmed.
                    confirmed = client.logout_verified
                    TRACE.update(stopped=client.stopped)
            finally:
                try:
                    if not page.is_closed():
                        estimate = ("1001000" if silent else "unknown" if interrupt and offline else
                                    "unknown" if shared else client.estimate)
                        page.evaluate("args=>window.wpVoice?.ended(...args)",
                                      [confirmed or client.logout_verified, client.stopped, estimate])
                        if offline and (silent or interrupt):
                            page.wait_for_timeout(400)
                            text = page.locator("body").aria_snapshot()
                            expected = "Estimated 1.001 credits" if silent else "Usage unconfirmed"
                            require(expected in text and "Bookmark saved" in text,
                                    "Missing session receipt or verified save")
                        capture("signed-out" if confirmed else "signout-failed")
                        if check_after_shutdown:
                            check_recovery(page, fixture, endpoint, actions, capture, lost_undo, flutter=flutter)
                            require(not errors and mutations == ["POST"], "Recovery changed another bookmark")
                        if interactive:
                            # Let the reader check the receipt at their own pace.
                            # Codex, the audio tracks and the account are already closed.
                            until = time.monotonic() + 300
                            while not page.is_closed() and time.monotonic() < until:
                                try:
                                    if not page.evaluate("!!window.wpVoice?.mounted"):
                                        break
                                    page.wait_for_timeout(250)
                                except Error:
                                    break
                finally:
                    browser.close()


def live_suite(batch, output=None, *, flutter=False):
    """One approved live batch: one managed sign-in, one ephemeral thread per turn, one logout.
    Stops on the conditions frozen in tests/fixtures/voice-suite.json before any live run."""
    plan = SUITE["live"]["batches"][batch]
    results, streak, stop, logout = [], 0, None, False
    client = Client(online=True, keep=keep_signin())
    try:
        client.initialize()
        for number, name in enumerate(plan, 1):
            if client.logged_in:
                # No API key or other account type can stand in for the managed plan session.
                require((client.account() or {}).get("type") == "chatgpt", "Managed ChatGPT account required")
            report("Turn %d of %d • %s" % (number, len(plan), name))
            failure = ""
            try:
                run("sample", output, case=CASES[name], shared=client, flutter=flutter, interrupt=name == "interruption")
            except Exception as exc:
                failure = str(exc) if type(exc) is RuntimeError else type(exc).__name__
            result = TRACE.get("result") or dict(case=name, outcome="unknown", stopped=client.stopped)
            results.append(result)
            if not client.logged_in:
                stop = "managed sign-in incomplete"
            elif result["outcome"] == "incorrect":
                stop = "incorrect or duplicate write, or unverified playback"
            elif result.get("page_errors") or "tool request" in failure:
                stop = "page error or tool call"
            elif result.get("stopped") is False:
                stop = "realtime stop unconfirmed"
            elif re.search(r"quota|rate limit|entitlement|sign in|unauthorized|401|403|429", failure):
                stop = "App Server refusal"
            else:
                streak = streak + 1 if result["outcome"] in ("timed-out", "unknown") else 0
                if streak >= 3:
                    stop = "three consecutive timed-out or unknown turns"
            if stop:
                report("Stop condition: " + stop)
                break
    finally:
        try:
            client.close()
            logout = True
        except Exception as exc:
            report("Close failed: " + (str(exc) if type(exc) is RuntimeError else type(exc).__name__))
        report("SUMMARY " + json.dumps(dict(batch=batch, planned=len(plan), turns=len(results), stop=stop,
                                            logout=logout and client.logout_verified, kept=client.keep and logout,
                                            results=results),
                                       sort_keys=True))
    return results


if __name__ == "__main__":
    lab_state.start()
    flutter = "--flutter" in sys.argv[1:]
    if flutter:
        sys.argv.remove("--flutter")
    options = {"--offline":"offline", "--offline-screen":"offline", "--offline-interrupt":"offline", "--offline-unconfirmed":"offline", "--offline-incomplete":"offline",
               "--offline-recovery":"offline", "--offline-undo-loss":"offline", "--offline-cancel":"offline",
               "--offline-conflict":"offline", "--offline-negation":"offline", "--offline-silence":"offline",
               "--offline-mismatch":"offline", "--offline-late":"offline",
               "--live-bookmark":"sample", "--try-sample":"sample", "--try-voice":"mic"}
    try:
        if "--keep-signin" in sys.argv[1:]:
            sys.argv.remove("--keep-signin")
            os.environ["WORDPERCH_LAB_KEEP_SIGNIN"] = "1"
        if sys.argv[1:] == ["--sign-out"]:
            sign_out()
            sys.exit(0)
        if len(sys.argv) in (3, 4) and sys.argv[1] == "--live-suite":
            require(sys.argv[2] in SUITE["live"]["batches"], "Choose a frozen live batch")
            results = live_suite(sys.argv[2], Path(sys.argv[3]) if len(sys.argv) == 4 else None, flutter=flutter)
            sys.exit(0 if len(results) == len(SUITE["live"]["batches"][sys.argv[2]]) else 1)
        require(len(sys.argv) in (2, 3) and sys.argv[1] in options, "Choose a supported voice check")
        flag = sys.argv[1]
        case = next((c for c in SUITE["cases"] if c["offline"] == flag), CASES["save"])
        run(options[flag], Path(sys.argv[2]) if len(sys.argv)==3 else None,
            flag.startswith("--try-"), case=case, flutter=flutter, silent=flag == "--offline-screen", interrupt=flag == "--offline-interrupt",
            recovery=flag in ("--offline-recovery", "--offline-undo-loss"), lost_undo=flag == "--offline-undo-loss",
            ambiguous={"--offline-unconfirmed": "question", "--offline-late": "late",
                "--offline-conflict": "conflict", "--offline-incomplete": "incomplete"}.get(flag))
    except UnverifiedReply:
        report("Bookmark saved. Spoken confirmation wording unverified.")
        sys.exit(3)
    except Exception as exc:
        report("Stopped: " + (str(exc) if type(exc) is RuntimeError else type(exc).__name__))
        sys.exit(1)
