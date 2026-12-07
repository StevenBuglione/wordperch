import threading
import unittest
from concurrent.futures import ThreadPoolExecutor

from reader_tools import ReaderTools, VERSION


class ReaderToolsTest(unittest.TestCase):
    def test_mcp_tool_call_returns_the_phones_actual_result(self):
        server = ReaderTools()
        token, turn = server.create()
        request = {"jsonrpc": "2.0", "id": 7, "method": "tools/call",
                   "params": {"name": "set_playback", "arguments": {"wpm": 350}}}
        self.assertTrue(server.rpc(request)["result"]["isError"])
        with ThreadPoolExecutor(max_workers=1) as pool:
            pending = pool.submit(server.rpc, request, token)
            call = turn.exchange()
            self.assertEqual(("tool", "set_playback", {"wpm": 350}), (call["state"], call["name"], call["arguments"]))
            result = {"status": "applied", "state": {"book": {"wpm": 350}}}
            # An agent waiting for the result proceeds independently of the phone exchange.
            threading.Thread(target=lambda: (pending.result(timeout=2), turn.finish({"state": "done"}))).start()
            self.assertEqual({"state": "done"}, turn.exchange(call["call"], result))
            self.assertEqual(result, pending.result()["result"]["structuredContent"])

    def test_mcp_discovery_validation_and_cancel(self):
        server = ReaderTools()
        request = {"jsonrpc": "2.0", "id": 1}
        self.assertEqual(VERSION, server.rpc({**request, "method": "initialize"})["result"]["protocolVersion"])
        tools = server.rpc({**request, "method": "tools/list"})["result"]["tools"]
        self.assertIn("open_edition", {tool["name"] for tool in tools})
        token, turn = server.create()
        request.update(method="tools/call", params={"name": "set_playback", "arguments": {"wpm": True}})
        self.assertEqual("invalid_arguments", server.rpc(request, token)["result"]["structuredContent"]["status"])
        with ThreadPoolExecutor(max_workers=1) as pool:
            request["params"]["arguments"]["wpm"] = 350
            pending = pool.submit(server.rpc, request, token)
            self.assertEqual("tool", turn.exchange()["state"])
            turn.cancel()
            self.assertEqual("unavailable", pending.result()["result"]["structuredContent"]["status"])

    def test_complete_intent_sequences_tools_and_keeps_ambiguity_read_only(self):
        from reader_tools import execute_intent
        calls = []

        def invoke(name, args):
            calls.append((name, args))
            if name == "search_library":
                return {"structuredContent": {"status": "available", "exact": args["query"] == "Dune",
                        "candidates": [{"id": "edition", "label": "Dune by Frank Herbert"}]}}
            return {"structuredContent": {"status": "applied", "message": name}}

        answer = execute_intent({"book": "Dune", "chapter": "2", "wpm": 350}, invoke)
        self.assertEqual(["search_library", "open_edition", "set_playback"], [name for name, _ in calls])
        self.assertEqual({"edition_id": "edition", "chapter": "2"}, calls[1][1])
        self.assertEqual("open_edition set_playback", answer["reply"])
        calls.clear()
        answer = execute_intent({"book": "down", "chapter": "2", "wpm": 350}, invoke)
        self.assertEqual(1, len(calls))
        self.assertEqual(["edition"], answer["choiceIds"])
