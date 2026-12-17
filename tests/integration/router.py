"""A stand-in for OpenRouter (#268), for comparing servers offline. It answers the JSON calls WordPerch's server makes
itself, ported from services/server/src/test/kotlin/wordperch/server/StandInRouter.kt; completions are never sent by
the server (OpenCode sends them from its sandbox), so they aren't here. Every key is synthetic.

It is served by tests/integration/receivers.py on its loopback listener under /openrouter/, and a server is pointed at
it with WORDPERCH_OPENROUTER_BASE and WORDPERCH_OPENROUTER_MODELS_URL (Receivers.env()). Without a queued answer:
    GET /openrouter/api/v1/models                     the public list, tests/fixtures/intelligence/openrouter-models.json
    GET /openrouter/api/v1/key                        the key's limits, for GOOD and OTHER; 401 for any other key
    GET /openrouter/api/v1/models/user                the account's allowed models: MODEL and synthetic/other
    GET /openrouter/api/v1/models/{model}/endpoints   one endpoint at no price for a :free model, else a paid one
    GET /openrouter/api/v1/generation?id=…            404 until a scenario queues a record
Anything else under /openrouter/ answers 404 as OpenRouter does. A scenario changes any answer, a failure included,
with the receivers' POST /control/answer, and reads what the server asked with GET /control/requests?prefix=/openrouter/.
"""
from pathlib import Path
from urllib.parse import urlsplit
import json

PREFIX = "/openrouter/api/v1"
GOOD = "sk-or-v1-" + "5e" * 32
OTHER = "sk-or-v1-" + "a7" * 32
REFUSED = "sk-or-v1-" + "0d" * 32
KEYS = (GOOD, OTHER)
MODEL = "synthetic/lantern-small:free"
MODELS = Path(__file__).resolve().parents[2] / "tests/fixtures/intelligence/openrouter-models.json"
NOT_FOUND = (404, json.dumps({"error": {"code": 404}}), {"Content-Type": "application/json"})


def json_answer(body, status=200):
    return status, json.dumps(body, separators=(",", ":")), {"Content-Type": "application/json"}


def key_limits():
    return {"data": {"label": "synthetic", "limit": 1, "usage": 0.5, "limit_remaining": 0.5, "limit_reset": None,
                     "is_free_tier": False, "is_management_key": False, "is_provisioning_key": False,
                     "organization_id": None, "rate_limit": {"requests": 10, "interval": "10s"}}}


def endpoints(model):
    free = model.endswith(":free")
    price = "0" if free else "0.000001"
    return {"data": {"id": model, "name": model, "endpoints": [{
        "name": "Synthetic | " + model, "provider_name": "Synthetic", "tag": "synthetic", "context_length": 32768,
        "pricing": {"prompt": price, "completion": price, "request": "0", "image": "0"},
        "status": 0, "supported_parameters": ["max_tokens", "temperature"]}]}}


def answer(method, target, headers):
    """The default answer to a request under /openrouter/: (status, body, headers), or None when it isn't one."""
    url = urlsplit(target)
    if not url.path.startswith(PREFIX + "/") or method != "GET":
        return NOT_FOUND if url.path.startswith("/openrouter/") else None
    path = url.path.removeprefix(PREFIX)
    if path == "/models":
        return 200, MODELS.read_text(encoding="utf-8"), {"Content-Type": "application/json"}
    bearer = dict((k.lower(), v) for k, v in headers).get("authorization", "").removeprefix("Bearer ")
    if bearer not in KEYS:
        return json_answer({"error": {"code": 401, "message": "User not found."}}, 401)
    if path == "/key":
        return json_answer(key_limits())
    if path == "/models/user":
        return json_answer({"data": [{"id": MODEL}, {"id": "synthetic/other"}]})
    if path.startswith("/models/") and path.endswith("/endpoints"):
        return json_answer(endpoints(path.removeprefix("/models/").removesuffix("/endpoints")))
    return NOT_FOUND
