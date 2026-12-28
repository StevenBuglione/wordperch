"""A browser check must never report a browser it didn't run in."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import asyncio
import contextlib
import io
from pathlib import Path
import re
import unittest
from unittest import mock

import browser
import model_requests


HERE = Path(__file__).resolve().parent


class Page:
    def __init__(self, engine):
        self.engine, self.context = engine, Opened()

    def evaluate(self, _):
        return self.engine

    def close(self):
        pass


class Opened:
    def __init__(self):
        self.scripts, self.heard, self.pages = [], {}, []

    def on(self, event, heard):
        self.heard[event] = heard

    def sends(self, method, path, body=None):
        sent = mock.Mock(method=method, url="http://127.0.0.1:1/api/v2/" + path, post_data_buffer=body and body.encode())
        type(sent).post_data = mock.PropertyMock(side_effect=UnicodeDecodeError("utf-8", b"\x9b", 0, 1, "a picture"))
        self.heard["request"](sent)

    def add_init_script(self, script):
        self.scripts.append(script)


class AsyncOpened(Opened):
    async def add_init_script(self, script):
        super().add_init_script(script)


class Program:
    """Stands in for one of Playwright's engines, whatever browser it really starts."""
    name = "webkit"
    version = "1.2"

    def __init__(self, engine):
        self.engine, self.closed = engine, False

    def launch(self, **options):
        self.options = options
        return self

    def new_page(self):
        return Page(self.engine)

    def new_context(self, **_):
        return Opened()

    def close(self):
        self.closed = True


class AsyncPage(Page):
    def __init__(self, engine):
        self.engine, self.context = engine, AsyncOpened()

    async def evaluate(self, script):
        return super().evaluate(script)

    async def close(self):
        pass


class AsyncProgram(Program):
    async def launch(self, **options):
        return super().launch(**options)

    async def new_page(self):
        return AsyncPage(self.engine)

    async def new_context(self, **_):
        return AsyncOpened()

    async def close(self):
        super().close()


class BrowserLauncherTest(unittest.TestCase):
    def setUp(self):
        self.room = mock.patch.object(browser, "wait_for_room").start()
        mock.patch.object(browser._Engine, "has_room", False).start()
        self.addCleanup(mock.patch.stopall)

    def test_a_check_looks_for_room_on_the_graphics_card_before_its_first_browser(self):
        self.launch(Program("firefox"), asked="firefox")
        self.room.assert_not_called()
        self.launch(Program("webkit"))
        self.launch(AsyncProgram("webkit"), browser._AsyncEngine)
        self.room.assert_called_once_with()

    def test_no_browser_starts_on_a_full_graphics_card(self):
        self.room.side_effect = SystemExit(77)
        for program, engine in ((Program("webkit"), browser._SyncEngine), (AsyncProgram("webkit"), browser._AsyncEngine)):
            with self.assertRaises(SystemExit):
                self.launch(program, engine)
            self.assertFalse(hasattr(program, "options"))

    def launch(self, program, engine=browser._SyncEngine, asked="webkit", **options):
        said = io.StringIO()
        with contextlib.redirect_stderr(said):
            started = engine(program, asked).launch(**options)
            if asyncio.iscoroutine(started):
                asyncio.run(started)
        return said.getvalue()

    def test_another_browser_under_the_same_name_is_refused(self):
        for program, engine in ((Program("chromium"), browser._SyncEngine), (AsyncProgram("chromium"), browser._AsyncEngine)):
            with self.assertRaisesRegex(RuntimeError, "Asked for webkit, but chromium 1.2 answered. Set WEBKIT_BIN"):
                self.launch(program, engine)
            self.assertTrue(program.closed)

    def test_the_result_names_the_browser_and_its_version(self):
        for program, engine in ((Program("webkit"), browser._SyncEngine), (AsyncProgram("webkit"), browser._AsyncEngine)):
            self.assertEqual(self.launch(program, engine), "browser: webkit 1.2\n")
            self.assertFalse(program.closed)

    def test_each_engine_has_its_own_program(self):
        with mock.patch.dict("os.environ", {"CHROME_BIN": "/chromium", "WEBKIT_BIN": "/webkit"}):
            program = Program("webkit")
            self.launch(program)
            self.assertEqual(program.options["executable_path"], "/webkit")
            self.launch(program, executable_path="/chosen")
            self.assertEqual(program.options["executable_path"], "/chosen")
        with mock.patch.dict("os.environ", {"CHROME_BIN": "/chromium"}):
            self.launch(program)
            self.assertIsNone(program.options["executable_path"])

    def test_webkit_shows_the_frame_just_drawn(self):
        program = Program("webkit")
        self.launch(program)
        self.assertEqual(program.new_context().scripts, [browser.NEWEST])
        program = AsyncProgram("webkit")
        self.launch(program, browser._AsyncEngine)
        self.assertEqual(asyncio.run(program.new_context()).scripts, [browser.NEWEST])

    def closing(self, method, path, body=None):
        program = Program("webkit")
        self.launch(program)
        program.new_context().sends(method, path, body)
        program.close()

    def test_a_request_to_a_model_that_the_check_never_named_fails_it(self):
        with mock.patch.object(model_requests, "_expected", set()):
            with self.assertRaisesRegex(AssertionError, r"never asked for: \['POST /api/v2/books/\{id\}/catch-up'\]"):
                self.closing("POST", "books/7/catch-up")
            self.closing("GET", "books/7/catch-up")
            self.closing("POST", "me/ai/ready")
            model_requests.asks_a_model("POST /api/v2/books/{id}/catch-up")
            self.closing("POST", "books/7/catch-up")
            with self.assertRaisesRegex(AssertionError, "messages"):
                self.closing("POST", "me/ai/threads/7/messages")
            with self.assertRaises(ValueError):
                model_requests.asks_a_model("POST /api/v2/me/ai/ready")

    def test_only_the_parts_of_study_that_stay_on_the_server_are_free(self):
        with mock.patch.object(model_requests, "_expected", set()):
            for quiet in ('{"mode": "progress"}', '{"mode": "grade"}', '{"mode": "quiz", "choice": "source"}'):
                self.closing("POST", "books/7/study", quiet)
            for asking in ('{"mode": "quiz"}', '{"mode": "explain", "choice": "auto"}', "", None, "not json"):
                with self.subTest(asking), self.assertRaisesRegex(AssertionError, "study"):
                    self.closing("POST", "books/7/study", asking)

    def test_an_async_check_is_held_to_the_same(self):
        async def ask():
            program = AsyncProgram("webkit")
            opened = await browser._AsyncEngine(program, "webkit").launch()
            (await opened.new_context()).sends("POST", "books/7/study")
            await opened.close()
        with mock.patch.object(model_requests, "_expected", set()), contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaisesRegex(AssertionError, "study"):
                asyncio.run(ask())

    def test_the_list_of_requests_to_a_model_comes_from_the_contract(self):
        needing = model_requests.needing_ai()
        self.assertGreater(len(needing), 30)
        self.assertEqual(set(model_requests.QUIET) - needing, set(), "An address that is gone needs no reason")
        self.assertLess(needing - set(model_requests.QUIET), set(model_requests.WATCHED))

    def test_no_check_names_a_request_while_it_is_imported(self):
        early = [path.name for path in sorted(HERE.glob("*.py")) if re.search(r"^asks_a_model\(", path.read_text(), re.M)]
        self.assertEqual(early, [], "Another check may share this one's code and ask nothing")

    def test_every_check_starts_its_browsers_here(self):
        direct = [path.name for path in sorted(HERE.glob("*.py"))
                  if path.name != "browser.py" and re.search(r"^\s*(from|import) playwright\b", path.read_text(), re.M)]
        self.assertEqual(direct, [], "Import sync_playwright, async_playwright and expect from browser instead")


if __name__ == "__main__":
    unittest.main()
