"""Check the OpenID Connect stand-in on its own: what a relying party sees, and the controls a test drives (#264)."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from base64 import b64encode, urlsafe_b64decode
from hashlib import sha256
from urllib.error import HTTPError
from urllib.parse import parse_qs, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener
import json
import time
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from oidc_provider import LOGOUT_EVENT, SHA256_DIGEST_INFO, TestProvider, b64url  # noqa: E402

CALLBACK = "http://127.0.0.1:9/api/v2/auth/oidc/callback"
VERIFIER = "v" * 43


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *_):
        return None


OPEN = build_opener(NoRedirect).open


def decode(part):
    return json.loads(urlsafe_b64decode(part + "=" * (-len(part) % 4)))


class ProviderTest(unittest.TestCase):
    def setUp(self):
        self.provider = TestProvider().start()
        self.addCleanup(self.provider.stop)
        self.provider.register("http://127.0.0.1:9")

    def get(self, path):
        try:
            with OPEN(self.provider.issuer + path) as reply:
                return reply.status, reply.headers, json.loads(reply.read() or b"null")
        except HTTPError as error:
            with error:
                return error.code, error.headers, json.loads(error.read() or b"null")

    def token(self, **form):
        secret = b64encode(f"{self.provider.client_id}:{self.provider.client_secret}".encode()).decode()
        request = Request(self.provider.issuer + "/token", data=urlencode(form).encode(), headers={
            "Authorization": "Basic " + secret, "Content-Type": "application/x-www-form-urlencoded"})
        try:
            with OPEN(request) as reply:
                return reply.status, json.loads(reply.read())
        except HTTPError as error:
            with error:
                return error.code, json.loads(error.read())

    def code(self, verifier=VERIFIER, redirect=CALLBACK):
        query = urlencode({
            "response_type": "code", "client_id": self.provider.client_id, "redirect_uri": redirect,
            "scope": "openid profile email", "state": "s" * 43, "nonce": "n" * 43, "code_challenge_method": "S256",
            "code_challenge": b64url(sha256(verifier.encode()).digest())})
        status, headers, _ = self.get("/authorize?" + query)
        self.assertEqual(302, status)
        back = urlsplit(headers["Location"])
        self.assertEqual(CALLBACK, back._replace(query="").geturl())
        answer = parse_qs(back.query)
        self.assertEqual(["s" * 43], answer["state"])
        return answer["code"][0]

    def verified(self, token):
        """The claims, after checking the RS256 signature against the published key."""
        header, claims, signature = token.split(".")
        _, _, keys = self.get("/jwks")
        key = keys["keys"][0]
        self.assertEqual((decode(header)["kid"], "RS256"), (key["kid"], key["alg"]))
        n = int.from_bytes(urlsafe_b64decode(key["n"] + "=" * (-len(key["n"]) % 4)), "big")
        e = int.from_bytes(urlsafe_b64decode(key["e"] + "=" * (-len(key["e"]) % 4)), "big")
        self.assertGreaterEqual(n.bit_length(), 2048)
        size = (n.bit_length() + 7) // 8
        signed = pow(int.from_bytes(urlsafe_b64decode(signature + "=" * (-len(signature) % 4)), "big"), e, n)
        digest = SHA256_DIGEST_INFO + sha256(f"{header}.{claims}".encode()).digest()
        self.assertEqual(b"\x00\x01" + b"\xff" * (size - len(digest) - 3) + b"\x00" + digest, signed.to_bytes(size, "big"))
        return decode(header), decode(claims)

    def test_discovery_names_its_own_endpoints(self):
        status, _, document = self.get("/.well-known/openid-configuration")
        self.assertEqual(200, status)
        self.assertEqual(self.provider.issuer, document["issuer"])
        self.assertEqual(["S256"], document["code_challenge_methods_supported"])
        self.assertTrue(document["jwks_uri"].startswith(self.provider.issuer))

    def test_a_code_signs_in_the_chosen_user_once(self):
        self.provider.set_user(sub="reader-1", email="r@example.test", groups=["readers"], sid="session-1")
        status, tokens = self.token(grant_type="authorization_code", code=(code := self.code()),
                                    redirect_uri=CALLBACK, code_verifier=VERIFIER)
        self.assertEqual(200, status)
        _, claims = self.verified(tokens["id_token"])
        self.assertEqual(("reader-1", "session-1", ["readers"], "n" * 43, self.provider.client_id),
                         (claims["sub"], claims["sid"], claims["groups"], claims["nonce"], claims["aud"]))
        self.assertGreater(claims["exp"], time.time())
        again = self.token(grant_type="authorization_code", code=code, redirect_uri=CALLBACK, code_verifier=VERIFIER)
        self.assertEqual((400, {"error": "invalid_grant"}), again)

    def test_pkce_and_the_redirect_uri_are_checked(self):
        wrong = self.token(grant_type="authorization_code", code=self.code(), redirect_uri=CALLBACK,
                           code_verifier="w" * 43)
        self.assertEqual((400, {"error": "invalid_grant"}), wrong)
        status, _, _ = self.get("/authorize?" + urlencode({"client_id": self.provider.client_id,
                                                           "redirect_uri": "http://127.0.0.1:10/elsewhere"}))
        self.assertEqual(400, status)

    def test_refresh_tokens_rotate_and_can_be_revoked(self):
        _, first = self.token(grant_type="authorization_code", code=self.code(), redirect_uri=CALLBACK,
                              code_verifier=VERIFIER)
        status, second = self.token(grant_type="refresh_token", refresh_token=first["refresh_token"])
        self.assertEqual(200, status)
        self.assertNotIn("nonce", self.verified(second["id_token"])[1])
        self.assertEqual(400, self.token(grant_type="refresh_token", refresh_token=first["refresh_token"])[0])
        self.assertEqual(1, self.provider.revoke(sub="test-user"))
        self.assertEqual(400, self.token(grant_type="refresh_token", refresh_token=second["refresh_token"])[0])

    def test_controls_fail_and_expire(self):
        self.provider.fail_token(status=503, count=1)
        self.assertEqual(503, self.token(grant_type="authorization_code", code=self.code(), redirect_uri=CALLBACK,
                                         code_verifier=VERIFIER)[0])
        self.provider.expire(id_tokens=True)
        _, tokens = self.token(grant_type="authorization_code", code=self.code(), redirect_uri=CALLBACK,
                               code_verifier=VERIFIER)
        self.assertLess(self.verified(tokens["id_token"])[1]["exp"], time.time())
        self.provider.expire(refresh_tokens=True)
        self.assertEqual(400, self.token(grant_type="refresh_token", refresh_token=tokens["refresh_token"])[0])

    def test_logout_tokens_are_signed_and_never_carry_a_nonce(self):
        header, claims = self.verified(self.provider.logout_token(sid="session-1", jti="logout-1"))
        self.assertEqual("logout+jwt", header["typ"])
        self.assertEqual(({LOGOUT_EVENT: {}}, "session-1", "logout-1"), (claims["events"], claims["sid"], claims["jti"]))
        self.assertNotIn("nonce", claims)
        self.assertNotIn("sub", claims)
        with self.assertRaises(ValueError):
            self.provider.logout_token()


if __name__ == "__main__":
    unittest.main()
