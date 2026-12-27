"""What the server answered the app, for a check that reads the contents and not only the status.

Chromium sometimes calls a request aborted that the app has read to the end. The app has its answer then, but the browser
no longer does, and `response.json()` fails with "No data found for resource with given identifier". So a check doesn't
read contents from `page.expect_response`. It keeps them on their way to the app, which gets the same bytes:

    with answered(page, lambda r: r.url.endswith("/notes") and r.request.method == "POST") as saved:
        click(page, WORDS.commonSave)
    assert saved.value.ok and saved.value.json()["body"] == text

It waits and fails like `page.expect_response`: without such a request, or when the app didn't get its answer.
test_answers.py keeps other checks from reading contents any other way.
"""
from contextlib import contextmanager
import json
from weakref import WeakKeyDictionary


class Answer:
    """One answer with everything it said."""

    def __init__(self, request, reply):
        self.request, self.url, self.status, self.ok = request, request.url, reply.status, reply.ok
        self.headers, self._reply, self._body = reply.headers, reply, None

    def body(self):
        if self._body is None:
            self._body = self._reply.body()
        return self._body

    def text(self):
        return self.body().decode()

    def json(self):
        return json.loads(self.body())


class _Asked:
    """A request that has no answer yet, for a check that looks at `r.url` and `r.request`."""

    def __init__(self, request):
        self.request, self.url = request, request.url


class _Got:
    value = None


def _from_the_server(url):
    return "/api/v2/" in url


class _Route:
    """A page's route for the answers a check wants. It keeps their contents and passes everything else on.

    A page has one and keeps it. Playwright lets everything still on its way go when a route is taken off, also a request
    that had only passed through it, and the check's own route for that request then fails: "Route is already handled"."""

    def __init__(self, page):
        self.wanted, self.kept, self.on_their_way = [], [], 0
        page.route(_from_the_server, self.through)

    def through(self, route):
        asked = _Asked(route.request)
        if not any(wanted(asked) for wanted in self.wanted):
            return route.fallback()
        self.on_their_way += 1
        try:
            reply = route.fetch()
            one = Answer(route.request, reply)
            one.body()
            self.kept.append(one)
            route.fulfill(response=reply)
        finally:
            self.on_their_way -= 1

    def whole(self, response):
        """[response] with its contents. WebKit doesn't send a page's requests through its routes once the reader's
        service worker runs, and doesn't drop what was answered."""
        found = (one for one in self.kept if one.request == response.request)
        return next(found, None) or Answer(response.request, response)


_ROUTES = WeakKeyDictionary()


def _route(page):
    if page not in _ROUTES:
        _ROUTES[page] = _Route(page)
    return _ROUTES[page]


def answers(page, wanted):
    """Every answer from now on to a request that [wanted] picks by its `url` and `request`, in the order they come."""
    route, came = _route(page), []
    route.wanted.append(wanted)
    page.on("response", lambda response: came.append(route.whole(response)) if wanted(response) else None)
    return came


@contextmanager
def answered(page, wanted):
    """The first answer to a request that [wanted] picks. It is in `value` once the block has ended."""
    got, route = _Got(), _route(page)
    route.wanted.append(wanted)
    try:
        with page.expect_response(wanted) as heard:
            yield got
        response = heard.value
    finally:
        route.wanted.remove(wanted)
        # The app may have asked twice, and the check may close the page next. So nothing is left half-way.
        while route.on_their_way and not page.is_closed():
            page.wait_for_timeout(20)
    got.value = route.whole(response)
