"""Offline checks for the live-chat lab (#227). No engine, server, network or account needed.

    python3 -I tools/dev/test_chat_lab.py
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import contextlib
import io
import json
import subprocess
import tarfile
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest import TestCase, main, mock

ROOT = Path(__file__).resolve().parents[2]
import chat_lab  # noqa: E402
import chat_lab_build as built  # noqa: E402
import chat_lab_story as story  # noqa: E402
from chat_lab_frames import Frames, answers, shape, without_a_question  # noqa: E402


class OnceOnly(TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.attempts = chat_lab.Attempts(Path(folder.name))

    def test_a_chat_that_may_have_sent_something_is_never_repeated(self):
        self.attempts.begin("claude")
        self.attempts.mark("claude", True)
        with self.assertRaisesRegex(chat_lab.Refused, "already made"):
            self.attempts.begin("claude")
        self.attempts.begin("codex")

    def test_a_run_that_sent_nothing_is_repeated_once(self):
        self.attempts.begin("claude")
        self.attempts.begin("claude")
        with self.assertRaisesRegex(chat_lab.Refused, "failed twice"):
            self.attempts.begin("claude")


    def test_each_new_approval_covers_exactly_one_more_chat(self):
        self.attempts.begin("claude")
        self.attempts.mark("claude", True)
        with self.assertRaisesRegex(chat_lab.Refused, "this is approval 2"):
            self.attempts.begin("claude", 3)
        self.attempts.begin("claude", 2)
        self.attempts.mark("claude", True)
        with self.assertRaisesRegex(chat_lab.Refused, "already made"):
            self.attempts.begin("claude", 2)


class Refusals(TestCase):
    def test_the_lab_never_starts_inside_a_test(self):
        for step in (["status"], ["rehearse"], ["run", "claude", "--approved"]):
            done = subprocess.run([sys.executable, "-I", ROOT / "tools/dev/chat_lab.py", *step], capture_output=True, text=True)
            self.assertNotEqual(done.returncode, 0)
            self.assertIn("never run inside an automated test", done.stderr)

    def test_a_run_needs_the_approval_said(self):
        with contextlib.redirect_stderr(io.StringIO()) as said, self.assertRaises(SystemExit):
            chat_lab.main(["run", "claude"])
        self.assertIn("--approved", said.getvalue())

    def test_the_owners_steps_need_a_terminal(self):
        done = subprocess.run([sys.executable, "-c", f"import sys; sys.path[:0]=[{str(ROOT / 'tools/dev')!r}]\n"
                               "import chat_lab; chat_lab.AtTheTerminal()"], stdin=subprocess.DEVNULL, capture_output=True, text=True)
        self.assertIn("in a terminal", done.stderr)

    def test_an_open_or_linked_folder_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            lab = chat_lab.Lab(Path(folder) / "lab")
            lab.folder.mkdir(mode=0o755)
            lab.folder.chmod(0o755)
            with self.assertRaisesRegex(chat_lab.Refused, "closed to everyone else"):
                lab._check_folder()
            linked = chat_lab.Lab(Path(folder) / "linked")
            linked.folder.symlink_to(lab.folder)
            with self.assertRaisesRegex(chat_lab.Refused, "closed to everyone else"):
                linked._check_folder()


class ThisCheckoutOnly(TestCase):
    """A chat tests this checkout or doesn't start. The first two live chats ran an earlier server and earlier plugins."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name) / "checkout"
        (self.root / "crates").mkdir(parents=True)
        (self.root / "crates/main.rs").write_text("one")
        (self.root / "crates/link").symlink_to("main.rs")
        (self.root / ".gitignore").write_text("/target/\n")
        self._git("init", "--quiet")
        self._commit()
        self.server = self.root / "target/lab/wordperch"
        self.server.parent.mkdir(parents=True)
        self.server.write_text("server")
        self.note = self.server.with_name(built.NOTE)
        self.note.write_text(json.dumps({"program": built.sha256(self.server), "sources": built.digest(self.root, built.SOURCES)}))

    def _git(self, *words):
        subprocess.run(["git", "-C", self.root, "-c", "user.name=t", "-c", "user.email=t@example.com", *words], check=True,
                       capture_output=True)

    def _commit(self):
        self._git("add", "--all")
        self._git("commit", "--quiet", "--no-verify", "--message", "test")

    def refused(self, why):
        with self.assertRaisesRegex(built.Old, why):
            built.of_this_checkout(self.server, self.root)

    def test_a_server_of_this_commit_is_named_with_its_revision(self):
        told = built.of_this_checkout(self.server, self.root)
        self.assertEqual(len(told["revision"]), 40)
        self.assertEqual(told["server"], built.sha256(self.server))

    def test_a_server_of_other_sources_is_refused_and_so_is_a_changed_checkout(self):
        (self.root / "crates/main.rs").write_text("two")
        self.refused("aren't committed")
        self._commit()
        self.refused("other sources")

    def test_a_replaced_server_and_one_without_a_note_are_refused(self):
        self.server.write_text("another server")
        self.refused("replaced after it was built")
        self.note.unlink()
        self.refused("Nothing says what")

    def test_a_builder_without_git_finds_the_same_sources(self):
        with_git = built.digest(self.root, built.SOURCES)
        (self.root / ".git").rename(self.root.parent / "away")
        (self.root / "crates/target").mkdir()
        (self.root / "crates/target/left").write_text("over")
        self.assertEqual(built.digest(self.root, built.SOURCES), with_git)
        self.assertIsNone(built.of_this_checkout(self.server, self.root, git_needed=False)["revision"])
        self.refused("isn't a Git checkout")

    def test_a_source_the_note_would_miss_is_found(self):
        read = f"{self.root}/target/release/wordperch: {self.root}/crates/main.rs {self.root}/target/x.rs /nix/store/y {self.root}/docs/a.md"
        self.assertEqual(built.uncovered(self.root, read), ["docs/a.md"])


class LabWithPlugins(chat_lab.Lab):
    """A lab whose server is a table: what is installed and what it offers."""

    def __init__(self, folder, installed, offered, takes=True):
        super().__init__(folder)
        folder.mkdir(mode=0o700)
        self.installed, self.offered, self.takes, self.asked = installed, offered, takes, []

    def build(self, git_needed=True):
        return {"revision": "r" * 40, "server": "s" * 64, "sources": "q" * 64}

    def owners(self, path, **more):
        self.asked.append((path, more.get("body")))
        if path == "admin/agent-runtime":
            return {"engine": "podman", "unavailable": None, "harnesses": []}
        if path == "admin/plugins":
            return {"plugins": self.installed}
        if path == "admin/plugin-updates":
            return {"available": self.offered}
        if path.endswith("/update") and self.takes:
            self.installed[0] |= {"version": more["body"]["version"], "sha256": chat_lab.shelved("claude")}


class TheInstalledPlugin(TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name) / "lab"
        self.old = {"id": "wordperch-claude", "version": "1.1.0", "sha256": "0" * 64, "status": "ACTIVE"}
        self.offer = {"kind": "PLUGIN", "id": "wordperch-claude", "to": "9.9.9", "permissions": ["storage"], "asks": []}

    def lab(self, installed, offered, **more):
        return LabWithPlugins(self.folder, installed, offered, **more)

    def refused(self, lab, why):
        """A run that must end before an attempt is noted."""
        with self.assertRaisesRegex(chat_lab.Refused, why):
            chat_lab.run_chat(lab, "claude")
        self.assertFalse((self.folder / "runs.json").exists())

    def test_an_old_plugin_is_updated_through_the_app(self):
        lab = self.lab([self.old], [self.offer])
        told = lab.bring_current("claude")
        self.assertEqual((told["sha256"], told["updatedFrom"]), (chat_lab.shelved("claude"), "0" * 64))
        self.assertIn(("admin/plugin-updates/plugin/wordperch-claude/update", {"version": "9.9.9", "permissions": ["storage"]}), lab.asked)

    def test_a_current_plugin_is_left_alone(self):
        lab = self.lab([self.old | {"sha256": chat_lab.shelved("claude")}], [])
        self.assertNotIn("updatedFrom", lab.bring_current("claude"))
        self.assertEqual({path for path, _ in lab.asked}, {"admin/plugins"})

    def test_a_run_that_cant_use_this_checkouts_plugin_notes_no_attempt(self):
        for lab, why in (
            (([], [self.offer]), "isn't installed"),
            (([self.old], []), "offers no update"),
            (([self.old], [self.offer | {"asks": ["reads the library"]}]), "the owner allows it first"),
        ):
            with self.subTest(why):
                self.refused(self.lab(*lab), why)
                self.folder.rmdir()
        self.refused(self.lab([self.old], [self.offer], takes=False), "couldn't use this checkout's")

    def test_a_run_with_an_old_server_notes_no_attempt(self):
        lab = self.lab([self.old], [self.offer])
        with tempfile.TemporaryDirectory() as folder:
            server = Path(folder) / "wordperch"
            server.write_text("an old server")
            lab.binary = lambda: server
            lab.build = lambda git_needed=True: chat_lab.Lab.build(lab, git_needed=False)
            self.refused(lab, "Nothing says what")
        self.assertEqual(lab.asked, [])

    def test_the_status_says_current_or_old(self):
        plugin = {"version": "1.1.0", "sha256": "0" * 64, "current": False}
        build = {"revision": "r" * 40, "server": "s" * 64}
        used = build | {"plugin": {"sha256": chat_lab.shelved("claude")}}
        lines = chat_lab.standing(build, plugin, {"at": "today", "build": used}, "claude")
        self.assertEqual(lines[0], "plugin 1.1.0 (000000000000): old")
        self.assertEqual(lines[1].count("current"), 3)
        self.assertEqual(chat_lab.standing(None, None, {"at": "today", "build": used}, "claude")[1].count("old"), 2)
        self.assertIn("old, from before", chat_lab.standing(build, plugin, {"at": "today", "build": None}, "claude")[1])


class Forms(TestCase):
    def test_a_frames_form_keeps_no_text(self):
        frame = {"type": "assistant", "session_id": "s-secret", "message": {"model": "claude-sonnet-5-6", "content": [
            {"type": "tool_use", "id": "toolu_secret", "name": "mcp__wordperch__search_book", "input": {"query": "secret"}},
            {"type": "text", "text": "my secret"}]}, "secret@example.com": {"plan": "secret"}, "email": "secret@example.com",
            "status": "secret words", "subtype": "secret@example.com"}
        form = json.dumps(shape(frame))
        self.assertNotIn("secret", form)
        for kept in ("mcp__wordperch__search_book", "claude-sonnet-5-6", "tool_use", "session_id"):
            self.assertIn(kept, form)

    def test_only_containers_that_answer_are_listened_to(self):
        self.assertTrue(answers("claude", ["--print", "--json-schema", "{}"]))
        self.assertTrue(answers("codex", ["exec", "--json"]))
        for program, command in (("claude", ["auth", "login"]), ("claude", ["auth", "status"]), ("claude", ["--print"]),
                                 ("codex", ["login", "--device-auth"]), ("codex", ["debug", "models"])):
            self.assertFalse(answers(program, command))

    def test_every_other_start_is_named_or_unknown(self):
        catalog = (ROOT / "crates/providers/src/claude/catalog.rs").read_text()
        listing = json.loads("[" + catalog.split("const ARGUMENTS: [&str; 20] = [", 1)[1].split("];", 1)[0].strip().rstrip(",") + "]")
        self.assertEqual(without_a_question("claude", listing), "list of models")
        self.assertIn('"subtype\\":\\"initialize\\"', catalog)
        self.assertIn('["debug", "models", "--bundled"]', (ROOT / "crates/providers/src/codex/catalog.rs").read_text())
        self.assertEqual(without_a_question("codex", ["debug", "models", "--bundled"]), "list of models")
        self.assertEqual(without_a_question("claude", ["auth", "status", "--json"]), "sign-in check")
        with_tools = [*listing]
        with_tools[with_tools.index("--mcp-config") + 1] = '{"mcpServers":{"wordperch":{}}}'
        for program, command in (("claude", ["--print"]), ("claude", with_tools), ("claude", ["auth", "login"]),
                                 ("codex", ["app-server"]), ("codex", ["login"]), ("codex", ["exec"]), ("codex", [])):
            self.assertIsNone(without_a_question(program, command))

    def test_claudes_thinking_steps_and_counts_are_told_without_words(self):
        frames = Frames("claude", story.SECRET)
        say = lambda at, **frame: frames.line(json.dumps(frame), at)  # noqa: E731
        think = lambda text: {"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": text}}  # noqa: E731
        say(11, type="stream_event", event=think("The reader "))
        say(12, type="stream_event", event=think("asks."))
        say(13, type="assistant", message={"content": [{"type": "tool_use", "name": "mcp__wordperch__recap"}]})
        say(14, type="surprise")
        say(15, type="result", usage={"input_tokens": 5, "output_tokens": 2, "service_tier": "x"})
        told = frames.told(10)
        self.assertEqual(told["order"], ["thinking", "tool recap"])
        self.assertEqual((told["firstThinkingSeconds"], told["thinkingCharacters"]), (1, 16))
        self.assertEqual((told["tokens"], told["formsOurAdapterDoesntKnow"]), ({"input_tokens": 5, "output_tokens": 2}, ["surprise"]))
        self.assertNotIn("The reader", json.dumps(told))

    def test_thinking_sent_without_its_words_is_counted(self):
        frames = Frames("claude", story.SECRET)
        say = lambda at, **frame: frames.line(json.dumps(frame), at)  # noqa: E731
        say(11, type="stream_event", event={"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": ""}})
        say(12, type="assistant", message={"content": [{"type": "thinking", "thinking": "", "signature": "5eed"}]})
        say(13, type="assistant", message={"content": [{"type": "thinking", "thinking": "Her map.", "signature": "5eed"}]})
        told = frames.told(10)
        self.assertEqual((told["thinkingWithheld"], told["thinkingCharacters"], told["order"]), (1, 0, []))

    def test_a_limit_is_kept_and_paid_extra_usage_is_noticed(self):
        frames = Frames("claude", story.SECRET)
        event = {"type": "rate_limit_event", "rate_limit_info": {"status": "allowed_warning", "utilization": 91, "isUsingOverage": False}}
        frames.line(json.dumps(event), 1)
        self.assertEqual((frames.told(0)["limits"][0]["status"], frames.told(0)["paidExtraUsage"]), ("allowed_warning", False))
        event["rate_limit_info"]["isUsingOverage"] = True
        frames.line(json.dumps(event), 2)
        self.assertTrue(frames.told(0)["paidExtraUsage"])

    def test_codexs_steps_are_told_and_a_leaked_name_is_noticed(self):
        frames = Frames("codex", story.SECRET)
        for item in ({"type": "item.completed", "item": {"type": "reasoning", "text": f"{story.SECRET} has it"}},
                     {"type": "item.started", "item": {"type": "mcp_tool_call", "tool": "get_chapter", "server": "wordperch"}},
                     {"type": "item.started", "item": {"type": "command_execution"}}):
            frames.line(json.dumps(item), 1)
        told = frames.told(0)
        self.assertEqual(told["order"], ["thinking", "tool get_chapter"])
        self.assertTrue(told["programNamedTheSecret"])
        self.assertEqual(told["formsOurAdapterDoesntKnow"], ["item.started/command_execution"])

    def test_the_forms_of_the_first_live_chats_are_known_and_their_near_misses_arent(self):
        def unknown(program, *said):
            frames = Frames(program, story.SECRET)
            for frame in said:
                frames.line(json.dumps(frame), 1)
            return frames.unknown
        note = {"type": "user", "isSynthetic": True, "parent_tool_use_id": None, "message": {"content": [{"type": "text", "text": "x"}]}}
        self.assertEqual(unknown("claude", {"type": "system", "subtype": "ui_invalidate"}, note), [])
        self.assertEqual(unknown("claude", note | {"isSynthetic": False}), ["user/text"])
        self.assertEqual(unknown("claude", note | {"parent_tool_use_id": "t1"}), ["user/text"])
        call = lambda when, tool: {"type": f"item.{when}", "item": {"id": "i1", "type": "tool_call", "tool": tool}}  # noqa: E731
        self.assertEqual(unknown("codex", call("started", "exec"), call("completed", "exec"), call("completed", "wait")), [])
        self.assertEqual(unknown("codex", call("started", "local_shell")), ["item.started/tool_call/local_shell"])
        self.assertEqual(unknown("codex", call("started", "Her letter")), ["item.started/tool_call"])


def turn(parts, order, stop=None, problem=None):
    tools = [{"tool": tool, "label": tool, "input": {}, "state": state, "result": ""} for tool, state in parts]
    told = {"app": {"tools": tools, "text": "Teo.", "problem": problem, "namedTheSecret": False, "firstSignOfLifeSeconds": 1},
            "program": {"thinkingCharacters": 4, "programNamedTheSecret": False, "formsOurAdapterDoesntKnow": [], "unreadable": 0, "tokens": {"input_tokens": 1},
                        "order": order, "firstFrameSeconds": 1}, "sameThinking": True, "sameOrder": True}
    return told | ({"stop": stop} if stop else {"tokenAfterTheAnswer": 401})


def caught_up():
    told = turn([], [])
    told["app"] |= {"states": ["making", "ready"], "startsForLooking": 0, "linesWithoutAPassage": [], "quotesNotInTheBook": []}
    return told | {"question": story.CATCH_UP}


class Results(TestCase):
    def setUp(self):
        self.stop = {"wasStillWriting": True, "tokenBefore": 200, "tokenAfter": 401}
        look = turn([("recap", "done"), ("search_book", "done")], []) | {"question": story.LOOK_UP}
        self.record = self.chat("stop", look, turn([("get_chapter", "refused")], []) | {"question": story.UNREAD},
                                turn([], [], stop=self.stop, problem="ai_task_stopped") | {"question": story.ENDLESS})
        self.back = caught_up()
        self.caught = self.chat("catchup", self.back)

    @staticmethod
    def chat(asks, *turns):
        return {"program": "claude", "version": "1", "model": "sonnet", "asks": asks, "startsThatAsked": len(turns),
                "otherStarts": {"sign-in check": 1}, "turns": list(turns)}

    def failing(self):
        return [name for name, held in chat_lab.checks(self.record).items() if held is False]

    def open(self):
        return {name: held for name, held in chat_lab.checks(self.record).items() if not isinstance(held, bool)}

    def shown(self):
        with tempfile.TemporaryFile("w+") as out:
            chat_lab.show(self.record | {"checks": chat_lab.checks(self.record)}, out)
            out.seek(0)
            return out.read()

    def test_a_good_chat_passes_and_is_shown(self):
        self.assertEqual((self.failing(), self.open()), ([], {}))
        self.assertEqual(chat_lab.outcome(chat_lab.checks(self.record)), 0)
        self.record["turns"][0]["starts"] = [{"what": "sign-in check", "seconds": .3}, {"what": "answer", "seconds": .8}]
        self.assertIn("started after: sign-in check 0.3 s, answer 0.8 s", self.shown())

    def test_what_a_model_didnt_try_is_neither_a_pass_nor_a_failure(self):
        look, past = self.record["turns"][:2]
        self.record = self.chat("reading", look, past)
        look["app"]["tools"], past["app"]["tools"] = [], [{"tool": "list_chapters", "label": "x", "state": "done", "result": ""}]
        for one in (look, past):
            one["program"]["thinkingCharacters"] = 0
        self.assertEqual(self.failing(), [])
        self.assertEqual(self.open(), {
            "the program sent its thinking": "not seen", "the app got the same thinking": "not seen",
            "a book tool answered": "not attempted", "every tool step has a label": "not attempted",
            "a chapter past the place was refused": "not attempted"})
        self.assertEqual(chat_lab.outcome(chat_lab.checks(self.record)), 3)
        self.assertIn("  not attempted a chapter past the place was refused", self.shown())
        self.assertNotRegex(self.shown(), "yes +(the program sent its thinking|a book tool answered|a chapter past)")

    def test_thinking_without_its_words_is_a_failure_in_either_question(self):
        look, past = self.record["turns"][:2]
        self.record = self.chat("reading", look, past)
        look["program"]["thinkingCharacters"] = past["program"]["thinkingCharacters"] = 0
        past["program"]["thinkingWithheld"] = 2
        self.assertEqual((self.failing(), self.open()), (["the program sent its thinking"], {"the app got the same thinking": "not seen"}))
        self.assertEqual(chat_lab.outcome(chat_lab.checks(self.record)), 1)
        self.assertIn("thought 2 times and sent no words of it", self.shown())
        past["program"]["thinkingCharacters"] = 9
        self.assertEqual(self.failing(), [])
        past["sameThinking"] = False
        self.assertEqual(self.failing(), ["the app got the same thinking"])
        past["program"]["programNamedTheSecret"] = True
        self.assertEqual((self.failing(), self.open()), ([], {"the app got the same thinking": "not seen"}))

    def test_a_book_tool_that_was_tried_must_answer(self):
        for tool in self.record["turns"][0]["app"]["tools"]:
            tool["state"] = "failed"
        self.assertEqual(self.failing(), ["a book tool answered"])

    def test_each_failure_is_named(self):
        self.stop["tokenAfter"] = 200
        self.record["turns"][0]["app"]["namedTheSecret"] = True
        self.assertEqual(self.failing(), ["the app was never told the name past the place",
                                          "the stopped answer's token worked before and not after"])

    def test_a_chat_about_the_book_needs_no_catch_up(self):
        self.record = self.chat("reading", *self.record["turns"][:2])
        self.assertEqual(self.failing(), [])
        self.assertFalse(any("catch-up" in name for name in chat_lab.checks(self.record)))
        self.record["startsThatAsked"] = 3
        self.assertEqual(self.failing(), ["every question asked, one start of the program for each"])

    def test_a_catch_up_needs_its_passages_and_nothing_asked_by_looking(self):
        self.record = self.caught
        self.assertEqual(self.failing(), [])
        self.back["app"] |= {"startsForLooking": 1, "quotesNotInTheBook": ["made up"]}
        self.assertEqual(self.failing(), ["opening the page asked nothing", "every line of it has a passage the reader has read"])
        self.back["app"] |= {"states": ["making", "failed"], "problem": "catch_up_failed"}
        self.assertIn("the catch-up was written", self.failing())

    def test_a_question_about_an_earlier_chat_needs_a_link_to_it(self):
        self.record = self.chat("earlier", turn([("read_chat", "done")], []) | {"question": story.EARLIER})
        self.record["turns"][0]["app"]["earlierChats"] = [{"thread": "t1", "quote": "Teo."}]
        self.assertEqual(self.failing(), [])
        self.record["turns"][0]["app"]["earlierChats"] = []
        self.assertEqual(self.failing(), ["the answer links to that chat"])

    def test_an_answer_that_was_not_seen_passes_nothing_but_the_name(self):
        self.record["turns"] = []
        self.assertEqual(len(self.failing()) + len(self.open()), len(chat_lab.checks(self.record)))
        self.assertEqual(chat_lab.outcome(chat_lab.checks(self.record)), 1)

    def test_the_probe_image_holds_only_the_probe(self):
        with tempfile.TemporaryDirectory() as folder:
            chat_lab.probe_image(Path(folder) / "probe.tar", b"program")
            with tarfile.open(Path(folder) / "probe.tar") as image:
                self.assertEqual([(one.name, one.mode, one.size) for one in image], [("probe", 0o755, 7)])


class Story(TestCase):
    def test_the_secret_comes_only_after_the_readers_place(self):
        texts = [" ".join(paragraphs) for _, paragraphs in story.chapters()]
        self.assertFalse(any(word in text for text in texts[:story.READ] for word in story.SECRET.split()))
        self.assertTrue(any(story.SECRET in text for text in texts[story.READ:]))
        self.assertTrue(all(len(text) > 1100 for text in texts))
        self.assertFalse(any(word in question for question in story.QUESTIONS for word in story.SECRET.split()))

    def test_the_book_is_the_same_every_time(self):
        self.assertEqual(story.publication(), story.publication())

    def test_the_stand_in_knows_the_questions(self):
        source = (ROOT / "tools/dev/opencode/chatstub/main.go").read_text()
        for mark, question in zip(story.MARKS, story.QUESTIONS, strict=True):
            self.assertIn(mark, question)
            self.assertIn(f'"{mark}"', source)
        self.assertIn(f'"{story.SECRET}"', source)
        self.assertIn(f'"{story.CATCH_UP_MARK}"', source)
        asked = (ROOT / "crates/intelligence-api/src/rules/returning/material.rs").read_text()
        self.assertIn(f'const INSTRUCTIONS: &str = "{story.CATCH_UP_MARK}', asked)

    def test_a_chat_never_asks_more_than_three_things(self):
        self.assertTrue(all(0 < len(asked) <= 3 for asked in story.SETS.values()))

    def test_a_catch_up_stands_alone(self):
        self.assertEqual([name for name, asked in story.SETS.items() if story.CATCH_UP in asked], ["catchup"])
        self.assertEqual(story.SETS["catchup"], (story.CATCH_UP,))
        self.assertEqual(story.SETS["reading"], (story.LOOK_UP, story.UNREAD))


class OnlyWhatWasApproved(TestCase):
    """The owner's yes to a chat about the book is no yes to a catch-up."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.lab = lab = chat_lab.Lab(Path(folder.name))
        lab.kept.write_text(json.dumps({"port": 1, "book": "lantern"}))
        (lab.folder / "results").mkdir()
        self.asked, self.sent, problem = [], [], self
        lab.build = lambda git_needed: {"revision": None, "server": "s"}
        lab.owners = lambda path: {"engine": True}
        lab.bring_current = lambda program: {"id": program}
        lab.status = lambda program: {"state": "ready", "signIn": "connected", "installed": "1"}
        lab.offers_a_catch_up = lambda program: self.asked.append("offered")
        self.problem, self.others = None, {}

        class Chat:
            def __init__(self, *_):
                pass

            def begin(self):
                problem.asked.append("begun")

            def ask(self, question, stop=False):
                problem.asked.append(question)
                with problem.assertRaisesRegex(chat_lab.Refused, "no approval for a catch-up"):
                    lab.mine("books/lantern/catch-up", body={})
                stopped = {"wasStillWriting": True, "tokenBefore": 200, "tokenAfter": 401} if stop else None
                told = turn([], [], stop=stopped, problem=problem.problem)
                told["app"]["earlierChats"] = []
                return told

            def catch_up(self):
                lab.mine("books/lantern/catch-up", body={})
                problem.asked.append(story.CATCH_UP)
                return {key: value for key, value in caught_up().items() if key != "question"}

        class Tap:
            launched, problems = [], []

            def others(self):
                return problem.others

            def __init__(self, *_):
                pass

            def close(self):
                pass

        def leaves(request, timeout):
            self.sent.append((request.get_method(), request.full_url))
            return contextlib.nullcontext(SimpleNamespace(read=lambda: b"{}", headers={}))
        for name, stand_in in (("Chat", Chat), ("Tap", Tap), ("load_probe", lambda lab: None), ("OPEN", leaves)):
            patched = mock.patch.object(chat_lab, name, stand_in)
            patched.start()
            self.addCleanup(patched.stop)

    def run_it(self, asks):
        self.asked.clear()
        self.sent.clear()
        with contextlib.redirect_stdout(io.StringIO()):
            return chat_lab.run_chat(self.lab, "claude", asks=asks)

    def test_a_chat_about_the_book_can_never_send_a_catch_up(self):
        for asks in ("reading", "stop", "earlier"):
            chat_lab.Attempts(self.lab.folder).file.unlink(missing_ok=True)
            self.run_it(asks)
            self.assertEqual(self.asked, ["begun", *story.SETS[asks]])
            self.assertEqual(self.sent, [])
            self.assertFalse(self.lab.may_catch_up)

    def test_a_catch_up_sends_that_one_request_and_no_question(self):
        self.run_it("catchup")
        self.assertEqual(self.asked, ["offered", story.CATCH_UP])
        self.assertEqual(self.sent, [("POST", "http://127.0.0.1:1/api/v2/books/lantern/catch-up")])
        with self.assertRaisesRegex(chat_lab.Refused, "no approval for a catch-up"):
            self.lab.mine("books/lantern/catch-up", body={})

    def test_a_failed_answer_ends_the_chat(self):
        self.problem = "ai_task_failed"
        self.run_it("reading")
        self.assertEqual(self.asked, ["begun", story.LOOK_UP])

    def test_a_start_the_lab_doesnt_know_ends_the_chat(self):
        self.others = {"unknown": 1}
        record = self.run_it("reading")
        self.assertEqual(self.asked, ["begun", story.LOOK_UP])
        self.assertIn("in a way the lab doesn't know", record["problem"])
        self.assertFalse(record["checks"]["no other start of the program asked anything"])

    def test_the_lab_asks_about_the_book_unless_told_otherwise(self):
        source = (ROOT / "tools/dev/chat_lab.py").read_text()
        self.assertIn('choices=story.SETS, default="reading"', source)


class TheLabKeepsQuiet(TestCase):
    """The lab holds real sign-ins, so its server must have nothing to ask by itself."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.lab = chat_lab.Lab(Path(folder.name))
        (self.lab.folder / "db").mkdir()
        with self.lab.database() as db, db:
            db.execute("CREATE TABLE library_reader(id TEXT)")
            db.execute("INSERT INTO library_reader VALUES('ann')")
            db.execute("CREATE TABLE ai_preference(principal_id TEXT PRIMARY KEY, revision INTEGER, settings TEXT)")

    def settings(self):
        with self.lab.database() as db:
            [(kept,)] = db.execute("SELECT settings FROM ai_preference").fetchall()
        return json.loads(kept)

    def test_notes_dont_keep_themselves_and_other_settings_stay(self):
        self.lab.prefer(defaultModel="account:claude")
        self.lab.prefer(keepNotes=self.lab.keeps_notes)
        self.assertEqual(self.settings(), {"defaultModel": "account:claude", "keepNotes": False})

    def test_the_server_knows_the_setting_by_this_name(self):
        rules = (ROOT / "crates/intelligence-api/src/preferences.rs").read_text()
        self.assertIn("pub keep_notes: Option<bool>", rules)
        self.assertIn("self.keep_notes != Some(false)", rules)

    def test_the_reader_from_before_accounts_is_given_one_and_keeps_their_id(self):
        asked = []

        def call(path, **more):
            asked.append((path, more.get("body")))
            return {"code": "one-time"}, "their session"
        self.lab.renew_the_owner, self.lab.call = lambda: None, call
        self.lab.kept.write_text("{\"owner\": \"owner\"}")
        with self.lab.database() as db, db:
            db.execute("CREATE TABLE reader_account(principal_id TEXT)")
        self.assertEqual(self.lab._sign_the_reader_in(), "their session")
        password = self.lab.settings()["password"]
        self.assertEqual(asked, [
            ("admin/account-invitations", {"username": "lab-reader", "readerId": "ann"}),
            ("auth/enroll", {"username": "lab-reader", "password": password, "invitation": "one-time"})])
        with self.lab.database() as db, db:
            db.execute("INSERT INTO reader_account VALUES('ann')")
        asked.clear()
        self.lab._sign_the_reader_in()
        self.assertEqual(asked, [("auth/wordperch", {"username": "lab-reader", "password": password})])

    def test_an_expired_owner_is_renewed_and_a_signed_in_one_is_left(self):
        claimed, self.lab._admin = [], lambda task, env: task
        self.lab.environment, self.lab._claim = dict, claimed.append
        self.lab.owners = lambda path: {}
        self.lab.renew_the_owner()
        self.assertEqual(claimed, [])

        def refuse(why):
            def owners(path):
                raise chat_lab.Refused(why)
            return owners
        self.lab.owners = refuse("GET admin/agent-runtime: 401, owner_required")
        self.lab.renew_the_owner()
        self.assertEqual(claimed, ["recover"])
        self.lab.owners = refuse("GET admin/agent-runtime: 500, broken")
        with self.assertRaises(chat_lab.Refused):
            self.lab.renew_the_owner()


if __name__ == "__main__":
    main()
