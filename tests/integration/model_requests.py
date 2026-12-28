"""Which requests of the app can reach a model, and which of them a browser check expects.

WordPerch may never ask a model for something the reader didn't ask for. browser.py watches every browser it starts, and a
check fails when the app sends such a request and the check didn't name it first:

    asks_a_model("POST /api/v2/books/{id}/study")

It names it where it asks, never while it is imported: another check may share its code and ask nothing.
The list comes from the contract: every write that needs the permission to use AI. A new address is therefore watched from
its first day. A request counts when the app sends it, whether or not the check answers it itself.
"""
import json
from pathlib import Path
import re
from urllib.parse import urlsplit

OPERATIONS = Path(__file__).resolve().parents[2] / "crates/contract/src/operations"
PART = re.compile(r'path: "([^"]+)"|method: Method::(\w+)|needs: Needs::Permission\(Permission::(\w+)\)')

# These need the permission, and send nothing to a model. Each has its reason.
QUIET = {
    "POST /api/v2/me/ai/ready": "looks at the sign-in on the server and asks nothing",
    "POST /api/v2/me/voice/ready": "prepares a call on the server and asks nothing",
    "POST /api/v2/me/ai/threads": "makes an empty chat",
    "POST /api/v2/display/me/ai/threads": "makes an empty chat",
    "PATCH /api/v2/me/intelligence": "keeps a setting",
    "PUT /api/v2/me/books/{id}/intelligence": "keeps a setting",
    "POST /api/v2/me/agents": "makes a token",
    "PATCH /api/v2/me/agents/{id}": "changes a token",
    "DELETE /api/v2/editions/{edition}/study-jobs/{id}": "stops a task",
    "POST /api/v2/books/{id}/intelligence/prepare": "says what would be sent, and sends nothing",
    "POST /api/v2/display/books/{id}/intelligence/prepare": "says what would be sent, and sends nothing",
    "POST /api/v2/editions/{edition}/study-notes": "keeps an answer that is there already",
    "POST /api/v2/editions/{edition}/study-notes/{note}/revisions": "keeps the reader's own words",
    "POST /api/v2/books/{id}/read-to-place": "confirms how far the reader has read",
    "POST /api/v2/display/books/{id}/read-to-place": "confirms how far the reader has read",
}
# These can reach a model or a paid voice without needing that permission.
ALSO = {
    "POST /api/v2/me/added-books/{id}/lookup",
    "POST /api/v2/me/speech/{speaker}/readings",
    "POST /api/v2/me/speech/{speaker}/readings/timed",
    "POST /api/v2/display/me/speech/{speaker}/readings",
    "POST /api/v2/display/me/speech/{speaker}/readings/timed",
    "GET /api/v2/me/voice/live",
}
# One address does all of Study. These parts of it stay on the server.
QUIET_STUDY = ("progress", "grade")


def needing_ai():
    """Every write in the contract that needs the permission to use AI."""
    found = set()
    for source in sorted(OPERATIONS.rglob("*.rs")):
        path = method = None
        for named, sent, permission in PART.findall(source.read_text()):
            if named:
                path, method = named, None
            elif sent:
                method = sent.upper()
            elif permission == "UseAi" and path and method not in (None, "GET"):
                found.add(f"{method} {path}")
    return found


def _form(request):
    method, path = request.split(" ", 1)
    return method, re.compile("/".join("[^/]+" if part.startswith("{") else re.escape(part) for part in path.split("/")))


WATCHED = {request: _form(request) for request in sorted(needing_ai() - QUIET.keys() | ALSO)}
_expected = set()


def asks_a_model(*requests):
    """Names what this check makes the app ask. A name that isn't watched is a mistake in the check."""
    for request in requests:
        if request not in WATCHED:
            raise ValueError(f"{request} isn't a request that can reach a model")
        _expected.add(request)


def which(method, url):
    """The watched request that this is, or None."""
    path = urlsplit(url).path
    return next((request for request, (sent, form) in WATCHED.items() if sent == method and form.fullmatch(path)), None)


def _stays_here(request, sent):
    """Whether this Study request only reads or writes on the server."""
    if not request.endswith("/books/{id}/study"):
        return False
    try:
        # Read as bytes, and only here: other requests carry pictures and files.
        asked = json.loads(sent.post_data_buffer or b"{}")
    except ValueError:
        return False
    return asked.get("mode") in QUIET_STUDY or asked.get("choice") == "source"


class Watch:
    """Writes down what one browser asks a model without the check having named it."""
    every = []

    def __init__(self):
        self.unasked = []
        self.every.append(self)

    def on(self, context):
        context.on("request", lambda request: self._note(request.method, request.url, request))
        context.on("page", self._calls)
        for page in context.pages:
            self._calls(page)

    def _calls(self, page):
        page.on("websocket", lambda socket: self._note("GET", socket.url))

    def _note(self, method, url, sent=None):
        request = which(method, url)
        if request and request not in _expected and not _stays_here(request, sent):
            self.unasked.append(request)

    def check(self):
        if self.unasked:
            unasked, self.unasked = self.unasked, []
            raise AssertionError(f"The app asked a model for something this check never asked for: {unasked}")


def nothing_unasked():
    """For a check that ends without closing its browsers."""
    for watch in Watch.every:
        watch.check()
