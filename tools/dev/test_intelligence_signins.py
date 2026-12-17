"""Offline checks for the developer-only private sign-in terminal."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import contextlib
import io
import json
import os
from pathlib import Path
import runpy
import socket
import subprocess
import sys
import tempfile
from unittest import main, mock, TestCase

HERE = Path(__file__).resolve().parent
harness = runpy.run_path(str(HERE / "intelligence_harness_lab.py"))
desktop = runpy.run_path(str(HERE / "intelligence_desktop_lab.py"))
google = runpy.run_path(str(HERE / "antigravity_explain_lab.py"))


class PersonalGemini(TestCase):
    def test_sample_requires_complete_words_and_original_roles(self):
        check = google["matches_sample"]
        self.assertTrue(check("Mara left Jory the key by the river."))
        for text in ["Jory left Mara the key by the river.", "Mara left Jory a donkey by the river.",
                     "Mara didn't leave Jory a key by the river.", "Mara left Jory the key by the river. https://example.org"]:
            self.assertFalse(check(text))

    def test_protocol_does_not_wait_forever_for_partial_lines_or_grant_tools(self):
        for line, error in [(b'{"partial":', TimeoutError),
                            (b'{"jsonrpc":"2.0","id":2,"method":"session/request_permission"}\n', RuntimeError),
                            (b'{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"tool_call"}}}\n', RuntimeError)]:
            read, write = os.pipe()
            with os.fdopen(read, "rb") as source, os.fdopen(write, "wb", buffering=0) as sink, \
                    contextlib.redirect_stdout(io.StringIO()):
                sink.write(line)
                child = mock.Mock(stdout=source, stdin=io.BytesIO())
                with self.assertRaises(error):
                    google["ACP"](child, HERE).call("initialize", {}, .05)

    def test_two_replies_in_one_read_remain_separate(self):
        read, write = os.pipe()
        with os.fdopen(read, "rb") as source, os.fdopen(write, "wb", buffering=0) as sink, \
                contextlib.redirect_stdout(io.StringIO()):
            client = google["ACP"](mock.Mock(stdout=source, stdin=io.BytesIO()), HERE)
            client.session = "sample"
            notice = dict(jsonrpc="2.0", method="session/update", params=dict(sessionId="sample",
                update=dict(sessionUpdate="agent_message_chunk", content=dict(type="text", text="Mara"))))
            end = dict(jsonrpc="2.0", id=1, result=dict(stopReason="end_turn"))
            sink.write((json.dumps(notice) + "\n" + json.dumps(end) + "\n").encode())
            self.assertEqual(client.call("session/prompt", {}, 1), end["result"])
            self.assertEqual(client.output, "Mara")

    def test_no_matching_model_stops_before_dispatch(self):
        client = google["ACP"](None, HERE)
        client.call = mock.Mock(side_effect=[
            dict(protocolVersion=1, authMethods=[dict(id="oauth-personal")]), {},
            dict(sessionId="sample", configOptions=[dict(id="mode", currentValue="default"),
                 dict(id="model", options=[dict(name="Auto Gemini"), dict(name="Gemini Image")])])])
        with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(RuntimeError):
            client.run()
        self.assertEqual([c.args[0] for c in client.call.call_args_list], ["initialize", "authenticate", "session/new"])


    def test_unattended_client_refuses_permission_and_records_tool_attempts(self):
        read, write = os.pipe()
        sent = io.BytesIO()
        with os.fdopen(read, "rb") as source, os.fdopen(write, "wb", buffering=0) as sink, \
                contextlib.redirect_stdout(io.StringIO()):
            client = google["ACP"](mock.Mock(stdout=source, stdin=sent), HERE, strict=False)
            client.session = "sample"
            ask = dict(jsonrpc="2.0", id=7, method="session/request_permission", params=dict(
                toolCall=dict(title="File /home/reader/book"), options=[dict(optionId="yes", kind="allow_once"),
                                                                        dict(optionId="no", kind="reject_once")]))
            failed = dict(jsonrpc="2.0", method="session/update", params=dict(sessionId="sample", update=dict(
                sessionUpdate="tool_call", kind="execute", status="failed", title="id")))
            end = dict(jsonrpc="2.0", id=1, result=dict(stopReason="end_turn"))
            sink.write("".join(json.dumps(m) + "\n" for m in (ask, failed, end)).encode())
            client.call("session/prompt", {}, 1)
        replies = [json.loads(line) for line in sent.getvalue().splitlines()]
        self.assertEqual(dict(outcome="selected", optionId="no"), replies[-1]["result"]["outcome"])
        self.assertEqual(["session/request_permission", None], [a.get("request") for a in client.attempts])
        self.assertEqual("failed", client.attempts[1]["status"])

    def test_proxy_admits_only_google_https(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "proxy.sock"
            proxy = google["Proxy"](path)
            try:
                for request, status in [(b"CONNECT example.com:443 HTTP/1.1", b"403"),
                                        (b"CONNECT oauth2.googleapis.com:80 HTTP/1.1", b"403"),
                                        (b"CONNECT 142.250.1.1:443 HTTP/1.1", b"403"),
                                        (b"CONNECT evilgoogleapis.com:443 HTTP/1.1", b"403"),
                                        (b"GET http://oauth2.googleapis.com/ HTTP/1.1", b"405")]:
                    with socket.socket(socket.AF_UNIX) as client:
                        client.connect(str(path))
                        client.sendall(request + b"\r\n\r\n")
                        self.assertIn(status, client.recv(64))
            finally:
                proxy.close()
            self.assertFalse([d for (verdict, d) in proxy.log if verdict == "allowed"])


class SignIns(TestCase):
    def test_enter_waits_for_explicit_decision(self):
        with mock.patch("builtins.input", side_effect=["", "go", " CONNECT ", "skip"]) as read, \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertTrue(harness["confirm"]())
            self.assertEqual(3, read.call_count)
            self.assertFalse(harness["confirm"]())

    def test_allowlist_excludes_generation_pairing_and_duplicates(self):
        desktop["validate"](["antigravity", "claude-console"])
        # The device-side ChatGPT and OpenRouter checks were retired with the connector (#260).
        for names in ([], ["claude"], ["antigravity", "antigravity"], ["openrouter"], ["chatgpt"], ["chatgpt-explain"],
                      ["chatgpt-reader"], ["--check"]):
            with self.assertRaises(ValueError):
                desktop["validate"](names)

    def test_status_never_accepts_a_url_or_private_cli_output(self):
        for text in ("claude https://example.com", "claude-console models 101", "claude-console models -1",
                     "antigravity models 9", "antigravity cleaned fixture-secret", "openrouter ready", "other ready"):
            self.assertFalse(desktop["safe_status"](text))

    def test_model_count_and_logout_are_the_only_anthropic_results(self):
        events = []
        report = lambda *event: events.append(event)
        with mock.patch("subprocess.run", return_value=subprocess.CompletedProcess([], 0)) as run, \
                mock.patch("subprocess.check_output", return_value=b'{"id":"fixture-private"}\n'), \
                contextlib.redirect_stdout(io.StringIO()):
            harness["sign_in"]("claude-console", ["ant"], report)
        self.assertEqual([("login",), ("catalog",), ("models", 1), ("logged-out",)], events)
        self.assertEqual("logout", run.call_args.args[0][2])

    def test_failed_login_still_attempts_cleanup_without_disclosing_exceptions(self):
        events = []
        with mock.patch("subprocess.run", side_effect=[subprocess.CalledProcessError(1, ["fixture-private"]),
                                                       subprocess.CompletedProcess([], 1)]), \
                contextlib.redirect_stdout(io.StringIO()), self.assertRaises(subprocess.CalledProcessError):
            harness["sign_in"]("claude-console", ["ant"], lambda *event: events.append(event))
        self.assertEqual([("login",), ("check-logout",)], events)

    def test_private_window_reports_only_stages_for_skip_failure_and_success(self):
        receiver, sender = socket.socketpair(socket.AF_UNIX, socket.SOCK_DGRAM)
        receiver.settimeout(0.5)
        with receiver, sender, mock.patch.object(sys.stdin, "isatty", return_value=True), \
                mock.patch.object(sys.stdout, "isatty", return_value=True), \
                mock.patch("builtins.print"), mock.patch("builtins.input", return_value=""), \
                mock.patch("runpy.run_path") as load:
            def harness_ending(outcome):
                def run_check(name, report):
                    report("ready")
                    if outcome == "incomplete":
                        raise RuntimeError("fixture-private")
                    report(outcome)
                return {"run_check": run_check}
            for expected in ("skipped", "incomplete", "cleaned"):
                load.return_value = harness_ending(expected)
                desktop["window"](["antigravity"], sender)
                self.assertEqual(["antigravity starting", "antigravity ready", "antigravity " + expected],
                                 [receiver.recv(128).decode() for _ in range(3)])


if __name__ == "__main__":
    main()
