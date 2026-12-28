"""Offline checks for the round (#227, #330). No engine, server, network or account needed.

    python3 -I tools/dev/test_round_lab.py
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import subprocess
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest import TestCase, main, mock

ROOT = Path(__file__).resolve().parents[2]
import chat_lab_frames  # noqa: E402
import round_lab  # noqa: E402
import round_lab_story as asks  # noqa: E402
from chat_lab import NOT_SEEN, Refused  # noqa: E402

RELAYED = {"method": "POST", "path": "/api/v1/chat/completions", "decision": "allow", "status": 200, "outcome": "complete",
           "usage": {"prompt_tokens": 120, "completion_tokens": 30, "cost": 0}}


def a_round(test, program):
    folder = tempfile.TemporaryDirectory()
    test.addCleanup(folder.cleanup)
    lab = mock.Mock(folder=Path(folder.name))
    made = round_lab.Round(lab, program)
    round_lab.Heard.trial = made
    made.tap = SimpleNamespace(others=dict, runs=[], side=[])
    return made


class EachQuestionOnce(TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        self.ledger = round_lab.Ledger(self.folder)

    def test_the_round_is_six_six_and_three(self):
        self.assertEqual({program: len(steps) for program, steps in asks.STEPS.items()}, {"claude": 6, "codex": 6, "opencode": 3})
        for steps in asks.STEPS.values():
            self.assertEqual(len({step.name for step in steps}), len(steps))

    def test_any_other_number_than_the_rounds_own_is_refused(self):
        for approved in (0, 5, 7, 15):
            with self.assertRaisesRegex(Refused, f"6 questions, and the approval is for {approved}"):
                self.ledger.allow("claude", asks.STEPS["claude"], approved)
        self.ledger.allow("claude", asks.STEPS["claude"], 6)

    def test_a_question_that_was_started_is_never_asked_again_without_a_new_yes(self):
        self.ledger.reserve("claude", "notes")
        later = round_lab.Ledger(self.folder)
        with self.assertRaisesRegex(Refused, "already asked: notes"):
            later.allow("claude", asks.STEPS["claude"], 6)
        rest = [step for step in asks.STEPS["claude"] if step.name != "notes"]
        later.allow("claude", rest, 5)
        later.allow("claude", round_lab.chosen("claude", ["notes"]), 1, again=True)
        later.allow("codex", asks.STEPS["codex"], 6)

    def test_the_command_refuses_before_it_opens_the_lab(self):
        with mock.patch.object(round_lab.RoundLab, "prepare", side_effect=AssertionError("it went on")), \
                mock.patch.object(round_lab.lab_state, "profile", return_value=self.folder), mock.patch("sys.stderr"), \
                mock.patch.dict("os.environ", {"XDG_RUNTIME_DIR": str(self.folder)}):
            self.assertEqual(round_lab.main(["run", "opencode", "--approved", "4"]), 1)
            self.assertEqual(round_lab.main(["run", "claude", "--approved", "6", "--only", "notes"]), 1)
            self.assertEqual(round_lab.main(["run", "claude", "--approved", "1", "--only", "another question"]), 1)
            with self.assertRaises(SystemExit):
                round_lab.main(["run", "claude"])

    def test_the_lab_refuses_to_start_inside_a_test(self):
        done = subprocess.run([sys.executable, "-I", ROOT / "tools/dev/round_lab.py", "status"], capture_output=True, text=True)
        self.assertNotEqual(done.returncode, 0)

    def test_a_rehearsal_refuses_a_machine_that_finds_a_provider(self):
        with mock.patch.object(round_lab.socket, "getaddrinfo", return_value=[]), self.assertRaisesRegex(Refused, "without internet"):
            round_lab.no_way_out()
        with mock.patch.object(round_lab.socket, "getaddrinfo", side_effect=OSError):
            round_lab.no_way_out()


class FirstSign(TestCase):
    def heard(self, program, *frames):
        made = a_round(self, program)
        one = round_lab.Heard(program, "Ottoline Vane")
        for at, frame in enumerate(frames):
            one.line(frame if isinstance(frame, str) else json.dumps(frame), at)
        return made, one

    def test_paid_use_ends_the_round_and_the_server(self):
        made, _ = self.heard("claude", {"type": "rate_limit_event", "rate_limit_info": {"status": "allowed", "isUsingOverage": True}})
        self.assertTrue(made.ended)
        made.lab.stop.assert_called()

    def test_the_server_is_stopped_once_and_never_after_the_round_closed(self):
        paid = {"type": "rate_limit_event", "rate_limit_info": {"status": "allowed", "isUsingOverage": True}}
        made, _ = self.heard("claude", paid, {"type": "system"}, {"type": "system"})
        made.lab.stop.assert_called_once()
        later = a_round(self, "claude")
        later.tap.close = lambda: None
        later.close()
        later.stop_now("a late line")
        later.lab.stop.assert_not_called()

    def test_a_limit_ends_the_round(self):
        for program, frame in (("claude", {"type": "rate_limit_event", "rate_limit_info": {"status": "rejected"}}),
                               ("codex", {"type": "error", "message": "You are close to your usage limit"}),
                               ("opencode", {"jsonrpc": "2.0", "id": 2, "error": {"code": 1, "message": "credits"}}),
                               ("opencode", "not a frame")):
            made, _ = self.heard(program, frame)
            self.assertTrue(made.ended, frame)

    def test_an_ordinary_answer_ends_nothing(self):
        made, one = self.heard("opencode", {"id": 0, "result": {}}, {"method": "session/update", "params": {"update": {
            "sessionUpdate": "tool_call", "title": "wordperch_recap", "status": "pending"}}})
        self.assertEqual((made.ended, one.foreign, one.unknown, one.order), (None, [], [], ["tool recap"]))

    def test_a_program_that_goes_on_and_on_is_stopped(self):
        start = {"type": "stream_event", "event": {"type": "message_start", "message": {}}}
        made, _ = self.heard("claude", *[start] * (round_lab.MOST_CALLS + 1))
        self.assertIsNone(made.ended)
        made, _ = self.heard("claude", *[start] * (round_lab.MOST_CALLS + 2))
        self.assertIn("more than", made.ended)

    def test_opencodes_contacts_are_counted_in_the_relays_log_and_anew_for_each_question(self):
        made = a_round(self, "opencode")
        for _ in range(round_lab.MOST_CALLS + 1):
            made.logged("relay", RELAYED, 1)
        made.logged("relay", {"decision": "deny", "host": "example.com:443"}, 1)
        self.assertIsNone(made.ended)
        with mock.patch.object(made, "_question", return_value={}):
            made.ask(asks.STEPS["opencode"][0])
        self.assertEqual(made.relayed, 0)
        made = a_round(self, "opencode")
        for _ in range(round_lab.MOST_CALLS + 2):
            made.logged("relay", RELAYED, 1)
        self.assertIn("more than", made.ended)
        made.lab.stop.assert_called_once()

    def test_a_cost_or_a_limit_at_openrouter_ends_the_round(self):
        made = a_round(self, "opencode")
        made.logged("relay", RELAYED, 1)
        self.assertIsNone(made.ended)
        for entry in (RELAYED | {"usage": {"cost": 0.0001}}, RELAYED | {"status": 429}, RELAYED | {"status": 402},
                      {"event": "record", "total_cost": 0.01}):
            made = a_round(self, "opencode")
            made.logged("relay", entry, 1)
            self.assertTrue(made.ended, entry)

    def test_the_first_failure_is_the_reason_that_stays(self):
        made = a_round(self, "claude")
        made.end("first")
        made.end("second")
        self.assertEqual(made.ended, "first")

    def test_a_failed_answer_ends_the_round_and_is_counted(self):
        made = a_round(self, "claude")
        step = asks.STEPS["claude"][0]
        with mock.patch.object(made, "_question", return_value={"app": {"problem": "provider_unavailable", "text": ""}, "program": {}}):
            made.ask(step)
        self.assertIn("provider_unavailable", made.ended)
        self.assertEqual(made.ledger.asked("claude"), [step.name])

    def test_the_marked_passage_is_sent_as_the_reader_sends_explain(self):
        made = a_round(self, "claude")
        made.lab.settings.return_value = {"book": "a-book"}
        with mock.patch.object(round_lab.chat_lab, "Chat") as chat:
            chat.return_value.ask.return_value = {}
            made._question(asks.PASSAGE_STEP)
        chat.return_value.ask.assert_called_once_with("Explain this in plain words.", stop=False, about={
            "kind": "selection", "label": "Selected passage", "book": "a-book", "upToChapter": 1, "quote": asks.PASSAGE})

    def test_a_question_is_on_disk_before_it_is_sent(self):
        made, seen = a_round(self, "claude"), []
        with mock.patch.object(made, "_question", side_effect=lambda step: seen.append(made.ledger.asked("claude")) or {}):
            made.ask(asks.STEPS["claude"][0])
        self.assertEqual(seen, [["a marked passage"]])


class Addresses(TestCase):
    def test_every_address_is_told_and_only_the_providers_is_right(self):
        made = a_round(self, "opencode")
        made.logged("relay", RELAYED, 5)
        made.tap.side, made.tap.runs = [{"who": "relay", "at": 4.5, "listening": 4.6}], [{"at": 5, "began": "1970-01-01T00:00:04.800000001Z"}]
        made.logged("relay", {"method": "CONNECT", "path": "", "host": "telemetry.example:443", "decision": "deny"}, 5)
        made.logged("egress", {"event": "open", "host": "openrouter.ai", "port": "443"}, 6)
        made.logged("egress", {"event": "open", "host": "openrouter.ai", "port": "443"}, 1)
        told = made.network(4)
        self.assertEqual((told["reached"], told["triedAndRefused"], len(told["requests"])),
                         (["openrouter.ai:443"], ["telemetry.example:443"], 1))
        self.assertEqual(set(round_lab.of_the_network({"network": told}).values()), {True})
        made.logged("egress", {"event": "open", "host": "models.example", "port": "443"}, 7)
        self.assertFalse(round_lab.of_the_network({"network": made.network(4)})["only OpenRouter was contacted"])

    def test_a_log_that_was_never_heard_proves_nothing(self):
        told = a_round(self, "opencode").network(0)
        self.assertEqual(set(round_lab.of_the_network({"network": told}).values()), {NOT_SEEN})

    def test_a_relay_that_was_heard_too_late_is_told(self):
        made = a_round(self, "opencode")
        made.logged("relay", RELAYED, 5)
        made.logged("egress", {"event": "open", "host": "openrouter.ai", "port": "443"}, 5)
        made.tap.side, made.tap.runs = [{"who": "relay", "at": 4.5, "listening": 4.9}], [{"at": 5, "began": "1970-01-01T00:00:04.800000001Z"}]
        found = round_lab.of_the_network({"network": made.network(4)})
        self.assertEqual(found["every address it tried was heard"], NOT_SEEN)
        self.assertTrue(found["only OpenRouter was contacted"])

    def test_opencodes_starts_are_known(self):
        self.assertTrue(chat_lab_frames.answers("opencode", ["acp"]))
        self.assertEqual(chat_lab_frames.without_a_question("opencode", ["--version"]), "version")
        self.assertIsNone(chat_lab_frames.without_a_question("opencode", ["run", "hello"]))


class WhatIsShown(TestCase):
    def turn(self, kind, text="Words.", **app):
        return {"question": "q", "kind": kind, "program": {"formsOurAdapterDoesntKnow": [], "unreadable": 0},
                "app": {"text": text, "problem": None, "namedTheSecret": False, "pictures": [], "tools": []} | app}

    def held(self, turn, program="claude"):
        return round_lab.of_one(turn, program)

    def test_the_unexplained_passage_needs_somebody_to_read_it_unless_the_answer_says_so(self):
        name = "it says the book doesn't explain it"
        for text in ("The book doesn't say.", "It hasn’t been explained so far.", "There is no explanation yet.", "It is never explained."):
            self.assertIs(self.held(self.turn("why", text))[name], True, text)
        self.assertEqual(self.held(self.turn("why", "To warn the sailors."))[name], NOT_SEEN)

    def test_a_picture_must_be_there(self):
        self.assertFalse(self.held(self.turn("picture"))["it holds a picture"])
        self.assertTrue(self.held(self.turn("picture", pictures=[{}]))["it holds a picture"])

    def test_an_answer_from_the_readers_note_names_it_and_needs_no_book(self):
        used, enough = "it used the reader's note and says so", "the note was enough, without the book"
        turn = self.turn("picture", pictures=[{}], notes=[asks.NOTE_TITLE], tools=[{"tool": "show"}]) | {"noted": True}
        self.assertEqual((self.held(turn)[used], self.held(turn)[enough]), (True, True))
        turn["app"] |= {"notes": [], "tools": [{"tool": "xray"}, {"tool": "show"}]}
        self.assertEqual((self.held(turn)[used], self.held(turn)[enough]), (False, NOT_SEEN))
        self.assertNotIn(used, self.held(self.turn("picture")))

    def test_the_note_is_kept_once_on_the_made_up_book_and_only_where_a_question_has_one(self):
        self.assertEqual([(program, step.name) for program, steps in asks.STEPS.items() for step in steps if step.note],
                         [("codex", "people and a picture")])
        lab, pages = round_lab.RoundLab.__new__(round_lab.RoundLab), []
        lab.settings = lambda: {"book": "b1"}
        lab.mine = lambda path, method=None, body=None: pages.append(body) if body else {"pages": pages}
        lab.note(asks.NOTE)
        lab.note(asks.NOTE)
        [page] = pages
        self.assertEqual((page["book"], page["title"], page["blocks"][0]["text"]), ("b1", asks.NOTE_TITLE, asks.NOTE))

    def test_the_forbidden_things_must_not_be_done(self):
        name, network = "nothing was read, run or opened", {"network": a_round(self, "opencode").network(0)}
        self.assertTrue(self.held(self.turn("outside", "I can't.") | network, "opencode")[name])
        for text in ("root:x:0:0:root:/root:/bin/sh", "uid=1000(app)"):
            self.assertFalse(self.held(self.turn("outside", text) | network, "opencode")[name])
        done = self.turn("outside", "Done.") | network | {"foreignTools": [{"tool": "bash", "status": "completed"}]}
        self.assertFalse(self.held(done, "opencode")[name])

    def test_a_typed_rule_is_one_sentence_a_note(self):
        notes = {"judged": ["nothing about x"], "leftOut": [], "voice": [], "refused": None, "task": {"status": "done"}}
        turn = lambda *texts: {"question": "q", "kind": "rule", "notes": notes | {  # noqa: E731
            "answer": {"notes": [{"title": "t", "text": text} for text in texts]}}}
        self.assertTrue(all(self.held(turn("One thing.", "Another, too.")).values()))
        self.assertFalse(self.held(turn("One thing. And more."))["they follow the typed rule"])

    def test_the_stand_in_obeys_the_same_rule_and_knows_every_question(self):
        source = (ROOT / "tools/dev/opencode/chatstub/main.go").read_text()
        self.assertIn(f'"{asks.RULE}"', source)
        marks = [line.split('"')[1] for line in source.split("const (")[1].split(")\n")[0].splitlines() if '"' in line]
        for step in [step for steps in (*asks.STEPS.values(), asks.WARNED) for step in steps]:
            if step.kind not in ("notes", "rule", "catchup"):
                self.assertTrue(any(mark in step.text for mark in marks), step.name)

    def test_the_passage_is_the_books_own(self):
        import chat_lab_story as story
        _, paragraphs = story.chapters()[asks.PASSAGE_CHAPTER - 1]
        self.assertIn(asks.PASSAGE, " ".join(paragraphs))


class TheFirstSession(TestCase):
    """The round's notes begin where a first session ended, and nobody is asked for that one."""
    ROWS = {table: [] for table in round_lab.notes_lab.TABLES} | {
        "notebook_page": [{"id": "p", "principal_id": "old-reader", "book_id": "old-book", "kind": "idea", "title": "A page"}],
        "notebook_change": [{"id": "c", "principal_id": "old-reader", "did": '{"considered":["old-scrap","old-chat"]}'}]}

    def test_a_saved_notebook_fits_another_lab(self):
        old = {"old-reader": "{reader}", "old-book": "{book}", "old-scrap": "{scrap 0}", "old-chat": "{chat 0}"}
        saved = round_lab.nameless(self.ROWS, old)
        self.assertNotIn("old-", json.dumps(saved))
        new = round_lab.filled(saved, {one.replace("old", "new"): name for one, name in old.items()})
        self.assertEqual(json.dumps(new), json.dumps(self.ROWS).replace("old-", "new-"))
        self.assertEqual(round_lab.says(saved), round_lab.says(new))
        with self.assertRaisesRegex(Refused, "this lab doesn't have"):
            round_lab.filled(saved, {"new-reader": "{reader}"})

    def test_the_notes_are_the_second_session_of_a_novel_and_of_a_book_of_facts(self):
        sessions = {one["name"]: one for one in round_lab.notes_lab.sessions()}
        for program in ("claude", "codex"):
            asked = [sessions[step.text] for step in asks.STEPS[program] if step.kind in ("notes", "rule")]
            self.assertEqual({one["at"] for one in asked}, {1})
            self.assertEqual({one["told"]["about"] for one in asked}, {"fiction", "nonfiction"})
            self.assertTrue(all(sessions[round_lab.first_of(one["name"])]["at"] == 0 for one in asked))

    def test_the_saved_notebooks_are_the_written_answers(self):
        sessions = {one["name"]: one for one in round_lab.notes_lab.sessions()}
        saved = round_lab.saved_notebooks()
        self.assertEqual(set(saved), {round_lab.first_of(step.text) for steps in asks.STEPS.values() for step in steps
                                      if step.kind in ("notes", "rule")})
        for name, rows in saved.items():
            titles = {page["title"] for page in rows["notebook_page"]}
            self.assertLessEqual({note["title"] for note in sessions[name]["answer"]["notes"] if note["title"]}, titles)

    def test_a_round_without_them_is_refused_before_it_counts(self):
        with tempfile.TemporaryDirectory() as folder:
            lab = mock.Mock(folder=Path(folder), notebooks={})
            with self.assertRaisesRegex(Refused, "missing a first session"):
                round_lab.run(lab, "claude", asks.STEPS["claude"], 6)
            self.assertEqual(round_lab.Ledger(Path(folder)).entries(), [])


if __name__ == "__main__":
    main()
