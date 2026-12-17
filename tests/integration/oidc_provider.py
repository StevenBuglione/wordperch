"""An OpenID Connect provider stand-in for tests (#264): loopback only, a fixed TEST key, no real account.

    with TestProvider() as provider:
        provider.register("http://127.0.0.1:8785")      # a server's callback is allowed
        provider.set_user(sub="reader-1", email="reader@example.test", groups=["readers"])
        token = provider.logout_token(sub="reader-1")    # a signed back-channel logout token

    python3 tests/integration/oidc_provider.py            # run one by hand; prints what to configure

It serves discovery, the JWKS, a non-interactive authorization endpoint (it sends the browser straight back with a
code for the configured test user), and a token endpoint for the authorization-code grant (PKCE S256 checked) and
the refresh-token grant (each refresh token is used once and replaced). ID tokens are signed RS256 with
TEST_KEY, a fixed 2048-bit key whose private half is in this file: PKCS#1 v1.5 over SHA-256, computed with
Python's integers, so no package is needed. It is a test key and must never sign anything real.

A test drives it through the methods below, or over HTTP below {issuer}/control (what
crates/wordperch-conformance does):
    GET  /control                 the current user, the last authorization request, the sessions issued
    POST /control/user            {"sub", "email", "email_verified", "name", "groups", "sid", "claims"}: the user the
                                  next authorizations sign in (it stays until changed)
    POST /control/token-failure   {"status": 503, "error": "temporarily_unavailable", "count": 1}: the token
                                  endpoint refuses the next `count` requests
    POST /control/revoke          {"refresh_token"} or {"sub"} or {}: revoke those refresh tokens (all with {})
    POST /control/expire          {"id_tokens": true} the next ID tokens are already expired (false undoes it);
                                  {"refresh_tokens": true} every refresh token issued so far expires now
    POST /control/logout-token    {"sub", "sid", "jti", "iat"}: a signed back-channel logout token
    POST /control/reset           back to the default user and no failures
"""
from base64 import b64decode, urlsafe_b64encode
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Lock, Thread
from urllib.parse import parse_qs, unquote_plus, urlencode, urlsplit
import json
import re
import secrets
import time

# A fixed RSA key for tests only (the two primes; the rest is derived). Never use it for anything real.
TEST_KEY_P = int(
    "f0fd6a18384bc4eade6c38dcf8a208c3bb14f3c03b27e29c86ef02e124cfa1df7905b29fcf7df63c4982ea997aad71686b70a51b260185f7"
    "efcbdb7424f4fef59628be52d2a6a0f7c524281933d66309425f79e69bdd329ee0282d98b4c6c0ea9f60915991ad846f18648637356cd5df"
    "2fffc4097fe386372f632c76cf77ba19", 16)
TEST_KEY_Q = int(
    "df7801ce62e6f47ba2056d1456ad5e9aeb933f749149b0712b465148cc13aab34cfa5ebfb1fc6513ded68cf9640bb8b4d13c336a0fd9faed"
    "a1d644bfe5d3626350e92ec639fdb243f156bf6c101832d9c32169ffa943a7a4d51b8bf651bb4e0ac22d145c245dc22b0c636f2c5476ed5e"
    "c99c827fc66bb8140ec5cbc607c0a88f", 16)
TEST_KEY_ID = "wordperch-test-key-1"
TEST_CLIENT_ID = "wordperch-test-client"
TEST_CLIENT_SECRET = "wordperch-test-client-secret-not-real"
LOGOUT_EVENT = "http://schemas.openid.net/event/backchannel-logout"
DEFAULT_USER = {"sub": "test-user", "email": "test-user@example.test", "email_verified": True,
                "name": "Test User", "groups": []}
# DER prefix of a SHA-256 DigestInfo (RFC 8017 9.2, note 1).
SHA256_DIGEST_INFO = bytes.fromhex("3031300d060960864801650304020105000420")
TOKEN = re.compile(r"[A-Za-z0-9_-]{43}")


class TestKey:
    """RS256 with plain integers: EMSA-PKCS1-v1_5 encoding, then the RSA private operation by the CRT."""

    def __init__(self, p=TEST_KEY_P, q=TEST_KEY_Q, e=65537):
        self.n, self.e = p * q, e
        d = pow(e, -1, (p - 1) * (q - 1))
        self.p, self.q, self.dp, self.dq, self.qinv = p, q, d % (p - 1), d % (q - 1), pow(q, -1, p)
        self.size = (self.n.bit_length() + 7) // 8

    def sign(self, message: bytes) -> bytes:
        digest = SHA256_DIGEST_INFO + sha256(message).digest()
        encoded = b"\x00\x01" + b"\xff" * (self.size - len(digest) - 3) + b"\x00" + digest
        m = int.from_bytes(encoded, "big")
        m1, m2 = pow(m, self.dp, self.p), pow(m, self.dq, self.q)
        signature = m2 + (self.qinv * (m1 - m2) % self.p) * self.q
        assert pow(signature, self.e, self.n) == m
        return signature.to_bytes(self.size, "big")

    def jwk(self):
        return {"kty": "RSA", "use": "sig", "alg": "RS256", "kid": TEST_KEY_ID,
                "n": b64url(self.n.to_bytes(self.size, "big")), "e": b64url(self.e.to_bytes(3, "big"))}


def b64url(data: bytes) -> str:
    return urlsafe_b64encode(data).rstrip(b"=").decode()


def jwt(key: TestKey, claims: dict, typ="JWT") -> str:
    header = {"alg": "RS256", "typ": typ, "kid": TEST_KEY_ID}
    signing = ".".join(b64url(json.dumps(part, separators=(",", ":")).encode()) for part in (header, claims))
    return signing + "." + b64url(key.sign(signing.encode()))


def loopback(uri: str) -> bool:
    parts = urlsplit(uri)
    return parts.scheme in ("http", "https") and parts.hostname in ("127.0.0.1", "localhost", "::1")


class TestProvider:
    """One provider on 127.0.0.1, in a background thread, shared by every server a test starts."""

    def __init__(self, client_id=TEST_CLIENT_ID, client_secret=TEST_CLIENT_SECRET, name="Test provider",
                 admin_group="wordperch-admins"):
        self.client_id, self.client_secret, self.name, self.admin_group = client_id, client_secret, name, admin_group
        self.key = TestKey()
        self.lock = Lock()
        self.redirect_uris = set()
        self._reset()
        self.http = ThreadingHTTPServer(("127.0.0.1", 0), self._handler())
        self.http.daemon_threads = True
        self.issuer = f"http://127.0.0.1:{self.http.server_port}"
        self.thread = Thread(target=self.http.serve_forever, name="oidc-provider", daemon=True)

    def _reset(self):
        self.user = dict(DEFAULT_USER)
        self.codes, self.refresh_tokens, self.sessions = {}, {}, []
        self.failures = []
        self.expired_id_tokens = False
        self.last_authorization = None

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.http.shutdown()
        self.http.server_close()

    def __enter__(self):
        return self.start()

    def __exit__(self, *_):
        self.stop()

    # What a test calls.

    def register(self, origin, base=""):
        """Allows a server's callback. Until one is registered, any loopback redirect URI is allowed."""
        with self.lock:
            self.redirect_uris.add(f"{origin.rstrip('/')}{base}/api/v2/auth/oidc/callback")

    def set_user(self, **user):
        """The account the next authorizations sign in: sub, email, email_verified, name, groups, sid, claims."""
        with self.lock:
            self.user = {**DEFAULT_USER, **user}
            return dict(self.user)

    def fail_token(self, status=503, error="temporarily_unavailable", count=1):
        with self.lock:
            self.failures = [(int(status), str(error))] * int(count)

    def revoke(self, refresh_token=None, sub=None):
        with self.lock:
            chosen = [t for t, grant in self.refresh_tokens.items() if not grant["revoked"]
                      and (refresh_token is None or t == refresh_token) and (sub is None or grant["user"]["sub"] == sub)]
            for token in chosen:
                self.refresh_tokens[token]["revoked"] = True
            return len(chosen)

    def expire(self, id_tokens=None, refresh_tokens=False):
        with self.lock:
            if id_tokens is not None:
                self.expired_id_tokens = bool(id_tokens)
            if refresh_tokens:
                for grant in self.refresh_tokens.values():
                    grant["expires"] = 0

    def logout_token(self, sub=None, sid=None, jti=None, iat=None):
        """A back-channel logout token naming an account, a provider session or both (Back-Channel Logout 1.0, 2.4)."""
        if sub is None and sid is None:
            raise ValueError("a logout token names a subject, a session or both")
        now = int(time.time()) if iat is None else int(iat)
        claims = {"iss": self.issuer, "aud": self.client_id, "iat": now, "exp": now + 120,
                  "jti": jti or secrets.token_hex(16), "events": {LOGOUT_EVENT: {}}}
        claims.update({k: v for k, v in (("sub", sub), ("sid", sid)) if v is not None})
        return jwt(self.key, claims, typ="logout+jwt")

    def reset(self):
        with self.lock:
            self._reset()

    def sign_in_settings(self):
        """The body of PUT /api/v2/admin/sign-in that sets this provider up, as the owner does in Admin."""
        return {"issuer": self.issuer, "clientId": self.client_id, "clientSecret": self.client_secret,
                "name": self.name, "roleClaim": "groups", "adminGroups": [self.admin_group], "readerGroups": []}

    def describe(self):
        """The descriptor's `oidc` entry (tests/integration/serve.py)."""
        return {"issuer": self.issuer, "client_id": self.client_id, "client_secret": self.client_secret,
                "name": self.name, "admin_group": self.admin_group, "control": self.issuer + "/control"}

    # The provider.

    def _discovery(self):
        return {
            "issuer": self.issuer,
            "authorization_endpoint": self.issuer + "/authorize",
            "token_endpoint": self.issuer + "/token",
            "jwks_uri": self.issuer + "/jwks",
            "end_session_endpoint": self.issuer + "/end-session",
            "response_types_supported": ["code"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "subject_types_supported": ["public"],
            "id_token_signing_alg_values_supported": ["RS256"],
            "code_challenge_methods_supported": ["S256"],
            "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post"],
            "scopes_supported": ["openid", "profile", "email", "groups", "offline_access"],
            "claims_supported": ["sub", "iss", "aud", "exp", "iat", "nonce", "sid", "email", "email_verified", "name",
                                 "groups"],
            "backchannel_logout_supported": True,
            "backchannel_logout_session_supported": True,
        }

    def _id_token(self, user, sid, nonce=None):
        now = int(time.time())
        claims = {"iss": self.issuer, "sub": user["sub"], "aud": self.client_id, "azp": self.client_id,
                  "iat": now, "auth_time": now, "exp": now - 3600 if self.expired_id_tokens else now + 300, "sid": sid,
                  "name": user.get("name"), "email": user.get("email"),
                  "email_verified": bool(user.get("email_verified", True)), "groups": list(user.get("groups") or [])}
        if nonce is not None:
            claims["nonce"] = nonce
        claims.update(user.get("claims") or {})
        return jwt(self.key, {k: v for k, v in claims.items() if v is not None})

    def _authorize(self, query):
        """Returns (status, headers, body). Signs the current user in without asking anything."""
        q = {k: v[-1] for k, v in parse_qs(query, keep_blank_values=True).items()}
        redirect = q.get("redirect_uri", "")
        with self.lock:
            allowed = redirect in self.redirect_uris if self.redirect_uris else loopback(redirect)
            if q.get("client_id") != self.client_id or not allowed:
                return 400, {}, {"error": "invalid_request", "error_description": "unknown client or redirect URI"}
            self.last_authorization = dict(q)
            problem = None
            if q.get("response_type") != "code":
                problem = "unsupported_response_type"
            elif "openid" not in q.get("scope", "").split() or q.get("code_challenge_method") != "S256" or \
                    not TOKEN.fullmatch(q.get("code_challenge", "")) or not q.get("state") or not q.get("nonce"):
                problem = "invalid_request"
            if problem:
                answer = {"error": problem, "state": q.get("state", "")}
            else:
                user = dict(self.user)
                sid = user.pop("sid", None) or "test-session-" + secrets.token_hex(8)
                self.sessions.append({"sid": sid, "sub": user["sub"]})
                code = secrets.token_hex(24)
                self.codes[code] = {"user": user, "sid": sid, "redirect_uri": redirect, "nonce": q["nonce"],
                                    "challenge": q["code_challenge"], "scope": q["scope"], "expires": time.time() + 60}
                answer = {"code": code, "state": q["state"]}
        location = redirect + ("&" if "?" in redirect else "?") + urlencode(answer)
        return 302, {"Location": location}, None

    def _client(self, headers, form):
        """The client from client_secret_basic (both parts form-encoded, RFC 6749 2.3.1) or client_secret_post."""
        auth = headers.get("Authorization", "")
        if auth.startswith("Basic "):
            try:
                user, _, password = b64decode(auth[6:]).decode().partition(":")
            except (ValueError, UnicodeDecodeError):
                return None
            client, secret = unquote_plus(user), unquote_plus(password)
        else:
            client, secret = form.get("client_id"), form.get("client_secret")
        return client if client == self.client_id and secrets.compare_digest(secret or "", self.client_secret) else None

    def _token(self, headers, body):
        if not headers.get("Content-Type", "").startswith("application/x-www-form-urlencoded"):
            return 400, {"error": "invalid_request"}
        form = {k: v[-1] for k, v in parse_qs(body.decode(), keep_blank_values=True).items()}
        if self._client(headers, form) is None:
            return 401, {"error": "invalid_client"}
        with self.lock:
            if self.failures:
                status, error = self.failures.pop(0)
                return status, {"error": error}
            grant_type = form.get("grant_type")
            if grant_type == "authorization_code":
                grant = self.codes.pop(form.get("code", ""), None)
                verifier = form.get("code_verifier", "")
                if grant is None or grant["expires"] < time.time() or grant["redirect_uri"] != form.get("redirect_uri") \
                        or b64url(sha256(verifier.encode()).digest()) != grant["challenge"]:
                    return 400, {"error": "invalid_grant"}
                user, sid, nonce, scope = grant["user"], grant["sid"], grant["nonce"], grant["scope"]
            elif grant_type == "refresh_token":
                grant = self.refresh_tokens.get(form.get("refresh_token", ""))
                if grant is None or grant["revoked"] or grant["expires"] < time.time():
                    return 400, {"error": "invalid_grant"}
                grant["revoked"] = True  # rotation: each refresh token is used once
                user, sid, nonce, scope = grant["user"], grant["sid"], None, grant["scope"]
            else:
                return 400, {"error": "unsupported_grant_type"}
            refresh = secrets.token_hex(32)
            self.refresh_tokens[refresh] = {"user": user, "sid": sid, "scope": scope, "revoked": False,
                                            "expires": time.time() + 30 * 86400}
            return 200, {"access_token": secrets.token_hex(32), "token_type": "Bearer", "expires_in": 300,
                         "scope": scope, "refresh_token": refresh, "id_token": self._id_token(user, sid, nonce)}

    def _control(self, method, path, body):
        if method == "GET" and path == "/control":
            with self.lock:
                return 200, {"issuer": self.issuer, "user": self.user, "last_authorization": self.last_authorization,
                             "sessions": self.sessions, "redirect_uris": sorted(self.redirect_uris)}
        try:
            data = json.loads(body or b"{}")
        except ValueError:
            return 400, {"error": "invalid_json"}
        if method != "POST" or not isinstance(data, dict):
            return 404, {"error": "not_found"}
        match path:
            case "/control/user":
                return 200, self.set_user(**data)
            case "/control/token-failure":
                self.fail_token(**data)
                return 200, {}
            case "/control/revoke":
                return 200, {"revoked": self.revoke(data.get("refresh_token"), data.get("sub"))}
            case "/control/expire":
                self.expire(data.get("id_tokens"), bool(data.get("refresh_tokens")))
                return 200, {}
            case "/control/logout-token":
                try:
                    return 200, {"logout_token": self.logout_token(**data)}
                except (TypeError, ValueError) as error:
                    return 400, {"error": str(error)}
            case "/control/reset":
                self.reset()
                return 200, {}
        return 404, {"error": "not_found"}

    def _handler(self):
        provider = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def reply(self, status, body=None, headers=None):
                data = b"" if body is None else json.dumps(body).encode()
                self.send_response(status)
                for name, value in {"Cache-Control": "no-store", **(headers or {})}.items():
                    self.send_header(name, value)
                if body is not None:
                    self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def body(self):
                return self.rfile.read(int(self.headers.get("Content-Length") or 0))

            def do_GET(self):
                path, _, query = self.path.partition("?")
                if path == "/.well-known/openid-configuration":
                    self.reply(200, provider._discovery())
                elif path == "/jwks":
                    self.reply(200, {"keys": [provider.key.jwk()]})
                elif path == "/authorize":
                    status, headers, body = provider._authorize(query)
                    self.reply(status, body, headers)
                elif path == "/end-session":
                    self.reply(200, {})
                elif path == "/control":
                    self.reply(*provider._control("GET", path, b""))
                else:
                    self.reply(404, {"error": "not_found"})

            def do_POST(self):
                path = self.path.partition("?")[0]
                if path == "/token":
                    self.reply(*provider._token(self.headers, self.body()))
                elif path.startswith("/control/"):
                    self.reply(*provider._control("POST", path, self.body()))
                else:
                    self.reply(404, {"error": "not_found"})

        return Handler


def main():
    with TestProvider() as provider:
        print(json.dumps({**provider.describe(), "sign_in_settings": provider.sign_in_settings()}, indent=2), flush=True)
        try:
            provider.thread.join()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
