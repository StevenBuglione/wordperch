"""answers.py without a browser, and that no check reads an answer's contents where Chromium may have dropped them."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import ast
from contextlib import contextmanager
from threading import Event, Thread
from types import SimpleNamespace
import unittest

from answers import answered, answers

HERE = pathlib.Path(__file__).resolve().parent
# What Chromium still knows of an answer it dropped.
SAFE = {"ok", "status", "status_text", "url", "request", "headers", "header_value", "all_headers"}


def unsafe(source):
    """The lines that read more than [SAFE] from what `expect_response` gave them."""
    tree, given = ast.parse(source), {}
    for block in ast.walk(tree):
        for item in block.items if isinstance(block, (ast.With, ast.AsyncWith)) else ():
            made = item.context_expr
            if isinstance(item.optional_vars, ast.Name) and isinstance(made, ast.Call):
                called = getattr(made.func, "attr", getattr(made.func, "id", ""))
                given.setdefault(item.optional_vars.id, []).append((block.lineno, called == "expect_response"))
    inside = {id(node.value): node.attr for node in ast.walk(tree) if isinstance(node, ast.Attribute)}
    for node in ast.walk(tree):
        if isinstance(node, ast.Attribute) and node.attr == "value" and isinstance(node.value, ast.Name):
            before = [risky for line, risky in sorted(given.get(node.value.id, [])) if line <= node.lineno]
            if before and before[-1] and inside.get(id(node)) not in SAFE:
                yield node.lineno


class Asked:
    """One request. Two to the same address are still two."""

    def __init__(self, url, method):
        self.url, self.method = url, method


class Page:
    """Stands in for a page: asks one request through its routes, as a browser does."""

    def __init__(self, contents=b'{"offset": 4}', routed=True):
        self.contents, self.routed, self.routes, self.passed, self.hears = contents, routed, [], [], []

    def route(self, address, handler):
        self.routes.append((address, handler))

    def unroute(self, address, handler):
        raise AssertionError("everything on its way through the route is let go, handled or not")

    def is_closed(self):
        return False

    def on(self, event, handler):
        self.hears.append(handler)

    def ask(self, url, method="GET"):
        contents, request = self.contents, Asked(url, method)
        reply = SimpleNamespace(status=200, ok=True, headers={}, body=lambda: contents)
        route = SimpleNamespace(request=request, fetch=lambda: reply, fallback=lambda: self.passed.append(url),
                                fulfill=lambda response: self.passed.append(response.body()))
        for address, handler in self.routes if self.routed else ():
            if address(url):
                handler(route)

        def left():
            if self.routed:
                raise RuntimeError("No data found for resource with given identifier")
            return contents

        self.last = SimpleNamespace(url=url, request=request, status=200, ok=True, headers={}, body=left)
        for handler in self.hears:
            handler(self.last)

    @contextmanager
    def expect_response(self, wanted):
        self.last, heard = None, SimpleNamespace()
        yield heard
        if self.last is None or not wanted(self.last):
            raise TimeoutError("no such answer")
        heard.value = self.last


class Answers(unittest.TestCase):
    PLACE = "http://127.0.0.1:1/api/v2/editions/1/progress"

    def test_the_contents_stay_when_the_browser_drops_them(self):
        page = Page()
        with answered(page, lambda r: r.url.endswith("/progress")) as place:
            page.ask(self.PLACE)
        self.assertEqual(place.value.json(), {"offset": 4})
        self.assertEqual((place.value.ok, place.value.status, place.value.request.method), (True, 200, "GET"))
        self.assertEqual(page.passed, [page.contents], "the app got something else")

    def test_an_app_that_asks_nothing_or_something_else_fails_the_check(self):
        for url, method in ((None, None), (self.PLACE, "GET"), (self.PLACE.replace("progress", "manifest"), "PUT")):
            page = Page()
            with self.subTest(url=url, method=method), self.assertRaises(TimeoutError):
                with answered(page, lambda r: r.url.endswith("/progress") and r.request.method == "PUT"):
                    if url:
                        page.ask(url, method)
            self.assertEqual(page.passed, [url] if url else [])

    def test_a_second_answer_on_its_way_still_reaches_the_app(self):
        page, sent, let_go = Page(), Event(), Event()

        def slow():
            sent.set()
            let_go.wait(20)
            return SimpleNamespace(status=200, ok=True, headers={}, body=lambda: b"2")

        def second(handler):
            handler(SimpleNamespace(request=Asked(self.PLACE, "GET"), fetch=slow,
                                    fulfill=lambda response: page.passed.append(response.body())))

        page.wait_for_timeout = lambda _: (let_go.set(), other.join(20))
        with answered(page, lambda r: r.url.endswith("/progress")) as place:
            other = Thread(target=second, args=(page.routes[0][1],))
            other.start()
            self.assertTrue(sent.wait(20))
            page.ask(self.PLACE)
            self.assertEqual(page.passed, [page.contents], "the second answer isn't on its way")
        self.assertEqual(page.passed, [page.contents, b"2"], "the block ended with an answer half-way")
        self.assertEqual(place.value.json(), {"offset": 4})

    def test_a_page_keeps_its_one_route_and_passes_on_what_nobody_wants_any_more(self):
        page = Page()
        for number in (1, 2):
            page.contents = b"%d" % number
            with answered(page, lambda r: r.url.endswith("/progress")) as place:
                page.ask(self.PLACE)
            self.assertEqual(place.value.json(), number)
        page.ask(self.PLACE)
        self.assertEqual(page.passed, [b"1", b"2", self.PLACE])
        self.assertEqual(len(page.routes), 1)

    def test_a_browser_that_goes_past_the_routes(self):
        page = Page(routed=False)
        with answered(page, lambda r: r.url.endswith("/progress")) as place:
            page.ask(self.PLACE)
        self.assertEqual(place.value.json(), {"offset": 4})

    def test_every_answer_in_order(self):
        for routed in (True, False):
            page = Page(routed=routed)
            came = answers(page, lambda r: r.request.method == "POST")
            for number in (1, 2):
                page.contents = b"%d" % number
                page.ask(self.PLACE, "POST")
                page.ask(self.PLACE)
            with self.subTest(routed=routed):
                self.assertEqual([one.json() for one in came], [1, 2])


class Checks(unittest.TestCase):
    def test_no_check_reads_contents_the_browser_may_have_dropped(self):
        found = [f"{path.name}:{line}" for path in sorted(HERE.glob("*.py")) if path.name != "answers.py"
                 for line in unsafe(path.read_text())]
        self.assertEqual(found, [], "use answered() from answers.py")

    def test_the_search_finds_each_way(self):
        start = "with page.expect_response(url) as got:\n    pass\n"
        for use, wrong in (("got.value.json()", 1), ("reply = got.value", 1), ("got.value.body()", 1), ("got.value.ok", 0),
                           ("got.value.request.post_data_json", 0)):
            with self.subTest(use=use):
                self.assertEqual(len(list(unsafe(start + use))), wrong)
        self.assertEqual(list(unsafe(start + "with answered(page, url) as got:\n    pass\ngot.value.json()")), [])


if __name__ == "__main__":
    unittest.main()
