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
        self.scripts = []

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
    def launch(self, program, engine=browser._SyncEngine, **options):
        said = io.StringIO()
        with contextlib.redirect_stderr(said):
            started = engine(program, "webkit").launch(**options)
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

    def test_every_check_starts_its_browsers_here(self):
        direct = [path.name for path in sorted(HERE.glob("*.py"))
                  if path.name != "browser.py" and re.search(r"^\s*(from|import) playwright\b", path.read_text(), re.M)]
        self.assertEqual(direct, [], "Import sync_playwright, async_playwright and expect from browser instead")


if __name__ == "__main__":
    unittest.main()
