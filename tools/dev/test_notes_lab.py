"""Offline checks for the notes trial (#330). No engine, server, network or account needed.

    python3 -I tools/dev/test_notes_lab.py
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import os
import subprocess
import tempfile
from pathlib import Path
from unittest import TestCase, main, mock

ROOT = Path(__file__).resolve().parents[2]
import notes_lab  # noqa: E402
from chat_lab import Refused  # noqa: E402


def notice(**info):
    return {"type": "rate_limit_event", "rate_limit_info": {"status": "allowed_warning", "utilization": .8} | info}


class TwentyAndNoMore(TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        self.ledger = notes_lab.Ledger(self.folder)

    def test_the_twenty_first_request_is_refused_even_after_a_restart(self):
        for number in range(12):
            self.ledger.reserve("codex", f"s{number}")
        for number in range(8):
            self.ledger.reserve("claude", f"s{number}")
        with self.assertRaisesRegex(Refused, "covers 20 requests and 20 were made"):
            notes_lab.Ledger(self.folder).reserve("codex", "another")
        self.assertEqual(self.ledger.used(), 20)

    def test_claude_gets_twelve_with_every_further_call_counted(self):
        for number in range(6):
            self.ledger.reserve("claude", f"s{number}")
            self.assertTrue(self.ledger.further())
        with self.assertRaisesRegex(Refused, "covers 12 requests to Claude and 12 were made"):
            self.ledger.reserve("claude", "another")
        self.ledger.reserve("codex", "s0")

    def test_a_program_that_goes_on_past_the_last_request_is_stopped(self):
        for number in range(12):
            self.ledger.reserve("claude", f"s{number}")
        self.assertFalse(self.ledger.further())

    def test_nothing_is_asked_twice(self):
        self.ledger.reserve("codex", "s0")
        with self.assertRaisesRegex(Refused, "already asked"):
            self.ledger.reserve("codex", "s0")


class Warnings(TestCase):
    def test_claude_goes_on_past_a_warning_and_nothing_else(self):
        self.assertIsNone(notes_lab.warning("claude", notice()))
        self.assertIsNone(notes_lab.warning("claude", notice(status="allowed")))
        self.assertIsNone(notes_lab.warning("claude", notice(utilization=.99)))
        for more in ({"status": "rejected"}, {"isUsingOverage": True}, {"overageEnabled": True, "utilization": .98},
                     {"overageEnabled": True, "utilization": 98}):
            self.assertIn("limit", notes_lab.warning("claude", notice(**more)), more)

    def test_chatgpt_stops_at_any_notice_or_failure(self):
        for frame in (notice(), {"type": "error", "message": "Reconnecting... 1/5"},
                      {"type": "turn.failed", "error": {"message": "You've hit your usage limit."}},
                      {"type": "item.completed", "item": {"type": "error", "message": "Upgrade your plan"}}):
            self.assertIsNotNone(notes_lab.warning("codex", frame), frame)
        self.assertIsNone(notes_lab.warning("codex", {"type": "turn.completed", "usage": {"input_tokens": 1}}))


class Counting(TestCase):
    class Trial:
        def __init__(self):
            self.more, self.whys, self.lost = 0, [], None

        def unread(self, why):
            self.lost = why

        def further(self, _):
            self.more += 1

        def warned(self, why):
            self.whys.append(why)

    def heard(self, program, *frames):
        notes_lab.Heard.trial = self.Trial()
        heard = notes_lab.Heard(program, "\0")
        for frame in frames:
            heard.line(json.dumps(frame), 1.0)
        return heard

    def test_every_reply_of_claude_after_the_first_is_one_more(self):
        start = {"type": "stream_event", "event": {"type": "message_start", "message": {"usage": {"input_tokens": 1}}}}
        heard = self.heard("claude", start, start, start, {"type": "result", "subtype": "success", "structured_output": {"notes": []}})
        self.assertEqual((heard.trial.more, heard.answer), (2, {"notes": []}))

    def test_the_first_frame_of_the_real_claude_is_read(self):
        """It carries an event that is a text. The lab met it on December 24, 2026, and the stand-in had left it out."""
        start = {"type": "stream_event", "event": {"type": "message_start", "message": {"usage": {"input_tokens": 2}}}}
        told = {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "StructuredOutput", "input": {"notes": []}}]}}
        heard = self.heard("claude", {"type": "system", "subtype": "ui_invalidate", "event": "text"}, start, notice(), told)
        self.assertEqual((heard.replies, heard.answer, len(heard.limits), heard.trial.lost), (1, {"notes": []}, 1, None))

    def test_a_frame_that_cannot_be_read_ends_the_trial(self):
        self.assertIn("AttributeError", self.heard("claude", {"type": "stream_event", "event": "text"}).trial.lost)

    def test_every_look_in_the_book_by_chatgpt_is_one_more(self):
        look = {"type": "item.completed", "item": {"type": "mcp_tool_call", "tool": "search_book"}}
        heard = self.heard("codex", look, {"type": "item.completed", "item": {"type": "agent_message", "text": '{"notes": []}'}})
        self.assertEqual((heard.trial.more, heard.answer), (1, {"notes": []}))


class Voice(TestCase):
    def test_a_note_speaks_to_the_reader_and_quotes_them_as_they_wrote(self):
        def found(text, kind="idea"):
            return notes_lab.voice({"notes": [{"title": "", "text": text, "kind": kind}], "ask": {"text": "What would you do?", "page": "n1"}})
        for text in ("The reader wonders if it is kindness.", "I know how that feels.", "Reader prefers the darn."):
            self.assertEqual(len(found(text)), 1, text)
        for text in ("You see this as kindness.", 'You wrote "I had to put the book down here."', "In the city, readers wait."):
            self.assertEqual(found(text), [], text)
        self.assertEqual(found("Could I keep a list like this?", "question"), [], "their own question, as they asked it")
        self.assertEqual(notes_lab.voice(None), [])


class Books(TestCase):
    def test_eight_sessions_and_each_mark_is_in_its_chapter(self):
        self.assertEqual(len(notes_lab.sessions()), 8)
        for one in notes_lab.sessions():
            for scrap in one["scraps"]:
                chapter = "\n".join(one["told"]["chapters"][scrap["chapter"] - 1])
                self.assertIn(scrap.get("quote") or "", chapter)
                self.assertLessEqual(scrap["chapter"], one["upTo"])

    def test_the_owner_is_renewed_only_in_the_labs_own_folder(self):
        with tempfile.TemporaryDirectory() as temporary, mock.patch.dict(os.environ, XDG_RUNTIME_DIR=temporary):
            lab = notes_lab.NotesLab(Path(temporary) / "wordperch-stable")
            env = {name: str(lab.folder) for name in ("HOME", "WORDPERCH_STATE_DIR", "WORDPERCH_ASSETS_DIR",
                                                      "WORDPERCH_PLUGINS_DIR", "WORDPERCH_KEY_FILE")}
            with mock.patch.object(lab, "environment", return_value=env), mock.patch.object(lab, "_admin") as admin:
                with mock.patch.object(notes_lab.lab_state, "profile", return_value=Path(temporary) / "chat"):
                    with self.assertRaisesRegex(notes_lab.Refused, "isn't the lab's folder"):
                        lab.only_made_up()
                lab.standing_in = True
                env["WORDPERCH_STATE_DIR"] = temporary
                with self.assertRaisesRegex(notes_lab.Refused, "outside the lab's folder"):
                    lab.only_made_up()
                with self.assertRaises(notes_lab.Refused):
                    lab.renew_owner()
                admin.assert_not_called()

    def test_the_trial_never_starts_inside_a_test(self):
        for step in (["status"], ["renew-owner"], ["rehearse"], ["run", "codex", "--sessions", "x", "--approved"]):
            done = subprocess.run([sys.executable, "-I", ROOT / "tools/dev/notes_lab.py", *step], capture_output=True, text=True)
            self.assertNotEqual(done.returncode, 0)


if __name__ == "__main__":
    main()
