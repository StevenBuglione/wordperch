"""Offline checks for the lab that lets one real agent set up a throwaway server (#344). No AI, network or machine.

    python3 -I tools/dev/test_agent_setup_lab.py
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import socket
import subprocess
import tempfile
from unittest import TestCase, main

import agent_setup_lab as lab

LINK = "http://localhost:8785/reader/#/setup?code=Ab3_-secret"


class Pretend:
    def __init__(self):
        self.asked = []

    def ask(self, **request):
        self.asked.append(request)
        return {"answer": "Yes."} if request["do"] == "tell" else {"exit": 0, "output": "done"}


class AgentSetupLab(TestCase):
    def test_it_never_starts_inside_a_test(self):
        done = subprocess.run([sys.executable, "-I", lab.__file__, "--one-run", "--computer", "false"],
                              capture_output=True, text=True, check=False)
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("never run inside an automated test", done.stderr)

    def test_the_sessions_stay_within_what_the_owner_is_told(self):
        self.assertLessEqual(sum(turns for _, turns, _ in lab.SESSIONS), 40)
        for _, turns, prompt in lab.SESSIONS:
            words = lab.words(prompt, turns, "sonnet")
            self.assertEqual(words[words.index("--max-turns") + 1], str(turns))
            self.assertEqual(words[words.index("--tools") + 1], "", "the program's own tools must be off")
            self.assertIn("name: wordperch-server", words[words.index("--append-system-prompt") + 1])

    def test_a_refusal_or_extra_cost_ends_the_run_and_a_warning_does_not(self):
        def limits(**info):
            return lab.refused({"type": "rate_limit_event", "rate_limit_info": info})

        self.assertIsNone(limits(status="allowed"))
        self.assertIsNone(limits(status="allowed_warning", isUsingOverage=False))
        self.assertIn("refused", limits(status="rejected"))
        self.assertIn("extra", limits(status="allowed", isUsingOverage=True))
        self.assertIn("rate_limit", lab.refused({"type": "assistant", "error": "rate_limit", "message": {}}))
        self.assertIn("failed", lab.refused({"type": "system", "subtype": "api_retry", "error": "server_error"}))
        self.assertIsNone(lab.refused({"type": "assistant", "message": {"id": "1"}}))

    def test_a_setup_code_is_never_kept(self):
        self.assertNotIn("secret", lab.hidden(json.dumps({"text": LINK})))

    def test_only_the_two_tools_reach_the_computer(self):
        with tempfile.TemporaryDirectory() as folder:
            path, computer = pathlib.Path(folder) / "tools.sock", Pretend()
            desk = lab.Desk(path, computer, most=2)

            def ask(method, **params):
                body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
                with socket.socket(socket.AF_UNIX) as client:
                    client.connect(str(path))
                    client.sendall(b"POST /mcp HTTP/1.1\r\nHost: x\r\nConnection: close\r\n"
                                   b"Content-Length: %d\r\n\r\n" % len(body) + body)
                    said = b"".join(iter(lambda: client.recv(4096), b""))
                return json.loads(said.split(b"\r\n\r\n", 1)[1])

            try:
                self.assertEqual({tool["name"] for tool in ask("tools/list")["result"]["tools"]}, {"run", "tell_person"})
                self.assertIn("error", ask("tools/call", name="plant", arguments={"command": "x"}))
                self.assertIn("error", ask("resources/list"))
                ask("tools/call", name="run", arguments={"command": "uname"})
                ask("tools/call", name="tell_person", arguments={"message": "Is that right?"})
                last = ask("tools/call", name="run", arguments={"command": "too much"})
                self.assertIn("ended this session", last["result"]["content"][0]["text"])
            finally:
                desk.close()
            self.assertEqual([request["do"] for request in computer.asked], ["run", "tell"])


if __name__ == "__main__":
    main()
