#!/usr/bin/env python3
"""tools/release/plugin-list refuses whatever must not reach the public list, and never handles the password (#313).

The registries and signatures here are a dictionary. `tools/release/plugin-list rehearse` does the same steps with the
real tools and the server's own reader.
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import base64
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
loader = importlib.machinery.SourceFileLoader("plugin_list", str(ROOT / "tools/release/plugin-list"))
plugin_list = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
loader.exec_module(plugin_list)
Refused = plugin_list.Refused
ADDRESS = "ghcr.io/example/wordperch-plugins"


def key(letter):
    return plugin_list.pem_of(plugin_list.P256 + b"\x04" + letter.encode() * 64)


FIRST, SPARE, STRANGER = key("a"), key("b"), key("c")


class Registries(dict):
    """What each registry holds: `tags`, `bodies` and `signatures`, by address."""

    def __missing__(self, address):
        self[address] = {"tags": {}, "bodies": {}, "signatures": {}}
        return self[address]


class FakePlace:
    held = Registries()

    def __init__(self, address, home, plain=False, signed_in=None):
        self.address, self.home, self.env, self.signed_in = address, Path(home), {}, signed_in
        self.here = self.held["staged" if address.startswith("127.") else address]

    def digest(self, tag):
        if tag not in self.here["tags"]:
            raise Refused("not found")
        return self.here["tags"][tag]

    def content(self, tag):
        return "", self.here["bodies"][self.digest(tag)]

    def push(self, file, media, tag, config=None):
        body = file.read_bytes()
        digest = f"sha256:{plugin_list.sha256(body)}"
        self.here["tags"][tag], self.here["bodies"][digest] = digest, body
        return digest

    def signed_by(self, digest, keys):
        return next((pem for pem in keys if pem in self.here["signatures"].get(digest, [])), None)


def copy(origin, target, tag):
    digest = origin.digest(tag)
    target.here["tags"][tag], target.here["bodies"][digest] = digest, origin.here["bodies"][digest]
    target.here["signatures"].setdefault(digest, []).extend(origin.here["signatures"].get(digest, []))


@contextlib.contextmanager
def registry(storage, home):
    yield "127.0.0.1:1"


@contextlib.contextmanager
def signed_in(address):
    yield "folder"


class PluginListTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        self.packages = self.folder / "plugins"
        self.packages.mkdir()
        FakePlace.held.clear()
        self.listed = ["lookup.wasm"]
        self.package("lookup.wasm", id="lookup", version="1.0.0")
        for name, stand_in in (("Place", FakePlace), ("copy", copy), ("local_registry", registry), ("git", self.git)):
            patch = mock.patch.object(plugin_list, name, stand_in)
            patch.start()
            self.addCleanup(patch.stop)
        self.desk = plugin_list.Desk(self.folder / "desk", ADDRESS, [FIRST, SPARE], plain=True)
        self.staged, self.public = FakePlace.held["staged"], FakePlace.held[ADDRESS]
        out = contextlib.redirect_stdout(io.StringIO())
        self.said = out.__enter__()
        self.addCleanup(out.__exit__, None, None, None)

    def git(self, command, *rest):
        return json.dumps({"name": "WordPerch", "plugins": self.listed}) if command == "show" else "c" * 40

    def package(self, file, body=b"\0asm", **manifest):
        manifest = {"name": "Lookup", "api": 2, "author": "WordPerch", "permissions": ["storage"]} | manifest
        (self.packages / file).write_bytes(body + b"\0wordperch-plugin" + json.dumps(manifest).encode())

    def prepare(self, first=False):
        plugin_list.prepare(self.desk, "HEAD", first, lambda commit, folder: self.packages)

    def signed(self, pem=FIRST):
        for digest in self.staged["tags"].values():
            self.staged["signatures"].setdefault(digest, []).append(pem)

    def publish(self, ask=lambda facts: True):
        plugin_list.publish(self.desk, ask, signed_in)

    def published(self, first=False, pem=FIRST):
        self.prepare(first)
        self.signed(pem)
        self.publish()

    def catalog(self):
        return json.loads(self.public["bodies"][self.public["tags"]["latest"]])

    def test_prepare_shows_what_would_be_published_and_publishes_nothing(self):
        self.prepare(first=True)
        self.assertEqual(self.public["tags"], {})
        shown = self.said.getvalue()
        for part in ("Lookup 1.0.0", "storage", "number 1", ADDRESS, self.staged["tags"]["latest"],
                     self.staged["tags"]["lookup-1.0.0"], "Nothing has been published"):
            self.assertIn(part, shown)

    def test_a_published_list_counts_up(self):
        self.published(first=True)
        self.assertEqual((self.catalog()["serial"], self.catalog()["plugins"][0]["version"]), (1, "1.0.0"))
        self.package("lookup.wasm", id="lookup", version="1.1.0")
        self.published()
        self.assertEqual((self.catalog()["serial"], self.catalog()["plugins"][0]["version"]), (2, "1.1.0"))

    def test_nothing_unsigned_or_signed_by_a_stranger_is_published(self):
        self.prepare(first=True)
        with self.assertRaisesRegex(Refused, "isn't signed"):
            self.publish()
        self.signed(STRANGER)
        with self.assertRaisesRegex(Refused, "isn't signed"):
            self.publish()
        self.assertEqual(self.public["tags"], {})

    def test_nothing_is_published_without_a_yes_from_a_person(self):
        self.prepare(first=True)
        self.signed()
        with self.assertRaisesRegex(Refused, "Nothing was published"):
            self.publish(lambda facts: False)
        with mock.patch("sys.stdin", io.StringIO("publish\n")), self.assertRaisesRegex(Refused, "at a terminal"):
            self.publish(plugin_list.confirmed)
        self.assertEqual(self.public["tags"], {})

    def test_what_changed_after_it_was_prepared_is_not_published(self):
        self.prepare(first=True)
        self.signed()
        self.staged["tags"]["lookup-1.0.0"] = self.staged["tags"]["latest"]
        with self.assertRaisesRegex(Refused, "changed since it was prepared"):
            self.publish()

    def test_an_older_or_equal_number_is_not_published(self):
        self.published(first=True)
        self.prepare()
        self.signed()
        self.publish()
        with self.assertRaisesRegex(Refused, "already at number 2"):
            self.publish()

    def test_a_changed_package_needs_a_new_version_and_never_goes_back(self):
        self.published(first=True)
        self.package("lookup.wasm", b"\0asm changed", id="lookup", version="1.0.0")
        with self.assertRaisesRegex(Refused, "Give it a new version"):
            self.prepare()
        self.package("lookup.wasm", id="lookup", version="0.9.0")
        with self.assertRaisesRegex(Refused, "older than the published"):
            self.prepare()

    def test_only_wordperchs_own_code_without_another_companys_program(self):
        self.package("lookup.wasm", id="lookup", version="1.0.0", author="Someone Else")
        with self.assertRaisesRegex(Refused, "author"):
            self.prepare(first=True)
        self.package("lookup.wasm", id="lookup", version="1.0.0", harness={"program": "claude"})
        with self.assertRaisesRegex(Refused, "another company's program"):
            self.prepare(first=True)

    def test_the_repositorys_own_list_follows_those_rules(self):
        names = json.loads((ROOT / plugin_list.LIST).read_text())["plugins"]
        found = [plugin_list.manifest_of((ROOT / "plugins" / name).read_bytes()) for name in names]
        for manifest in found:
            plugin_list.allowed(manifest)
        self.assertEqual([manifest["id"] for manifest in found], ["openlibrary", "wordperch-stump"])

    def test_code_that_is_not_on_main_is_refused(self):
        self.desk.plain = False
        with mock.patch("subprocess.run", return_value=mock.Mock(returncode=1)), \
                self.assertRaisesRegex(Refused, "isn't on origin/main"):
            self.prepare(first=True)

    def test_a_public_list_is_never_taken_for_missing(self):
        with self.assertRaisesRegex(Refused, "add --first"):
            self.prepare()
        self.published(first=True)
        with self.assertRaisesRegex(Refused, "Leave out --first"):
            self.prepare(first=True)
        self.public["signatures"].clear()
        with self.assertRaisesRegex(Refused, "Stop and find out why"):
            self.prepare()

    def test_a_block_list_keeps_what_was_blocked_before(self):
        self.published(first=True)
        for version in ("0.8.0", "0.9.0"):
            plugin_list.block(self.desk, "It lost notes.", version=("lookup", version))
            self.signed()
            self.publish()
        body = json.loads(self.public["bodies"][self.public["tags"]["blocked"]])
        self.assertEqual((body["serial"], [one["version"] for one in body["versions"]]), (2, ["0.8.0", "0.9.0"]))
        with self.assertRaisesRegex(Refused, "Say why"):
            plugin_list.block(self.desk, " ", version=("lookup", "1.0.0"))

    def test_the_spare_takes_over_from_a_stolen_key(self):
        self.published(first=True)
        thief = json.dumps({"format": 1, "serial": 2**63 - 1, "keys": [], "packages": [],
                            "versions": [{"plugin": "lookup", "version": "1.0.0", "reason": "x"}]}).encode()
        self.public["tags"]["blocked"] = "sha256:thief"
        self.public["bodies"]["sha256:thief"], self.public["signatures"]["sha256:thief"] = thief, [FIRST]
        plugin_list.block(self.desk, "It was stolen.", key=plugin_list.key_id(FIRST))
        self.signed(FIRST)
        with self.assertRaisesRegex(Refused, "spare"):
            self.publish()
        self.staged["signatures"].clear()
        self.signed(SPARE)
        self.publish()
        body = json.loads(self.public["bodies"][self.public["tags"]["blocked"]])
        built = json.loads((ROOT / plugin_list.BUILT_BLOCKS).read_text())
        self.assertEqual((body["serial"], body["versions"]), (built["serial"] + 1, built["versions"]))
        self.published(pem=SPARE)
        self.assertEqual(self.catalog()["serial"], 2)

    def test_signing_refuses_a_key_wordperch_does_not_know_and_needs_a_terminal(self):
        self.prepare(first=True)
        private = self.folder / "mine.key"
        with self.assertRaisesRegex(Refused, "No key at"):
            plugin_list.sign(self.desk, private)
        private.write_text("not read")
        private.with_suffix(".pub").write_text(STRANGER)
        with self.assertRaisesRegex(Refused, "isn't one WordPerch trusts"):
            plugin_list.sign(self.desk, private)
        private.with_suffix(".pub").write_text(FIRST)
        with mock.patch("sys.stdin", io.StringIO("password")), self.assertRaisesRegex(Refused, "in a terminal"):
            plugin_list.sign(self.desk, private)

    def test_the_tools_get_no_password_or_sign_in_from_the_environment(self):
        secret = {"COSIGN_PASSWORD": "x", "COSIGN_PRIVATE_KEY": "x", "GH_TOKEN": "x", "DOCKER_AUTH_CONFIG": "x"}
        with mock.patch.dict(os.environ, secret):
            given = plugin_list.clean(self.folder)
        self.assertFalse(set(secret) & set(given))
        self.assertEqual(given["DOCKER_CONFIG"], str(self.folder / "docker"))

    def test_a_key_is_never_replaced_or_kept_with_the_code(self):
        with self.assertRaisesRegex(Refused, "outside WordPerch"):
            plugin_list.make_key(False, ROOT / "keys")
        (self.folder / "wordperch-list.key").write_text("mine")
        with self.assertRaisesRegex(Refused, "left alone"):
            plugin_list.make_key(False, self.folder)
        self.assertEqual((self.folder / "wordperch-list.key").read_text(), "mine")

    def test_the_script_and_the_server_use_one_address_and_one_set_of_keys(self):
        self.assertRegex(plugin_list.public_address(), r"^ghcr\.io/[a-z0-9-]+/[a-z0-9-]+$")
        self.assertLessEqual(len(plugin_list.pinned_keys()), 2)
        text = "".join(FIRST.split("\n")[1:-2])
        sample = f'pub const WORDPERCH_KEYS: &[&str] = &[\n    "{text}",\n];'
        with mock.patch.object(plugin_list, "source", return_value=sample):
            self.assertEqual(plugin_list.pinned_keys(), [FIRST])
        self.assertEqual(base64.b64decode(text)[:26], plugin_list.P256)

    def test_github_has_to_allow_publishing_first(self):
        done = subprocess.CompletedProcess([], 0, stdout="Token scopes: 'repo'", stderr="")
        with mock.patch.object(plugin_list.shutil, "which", return_value="gh"), \
                mock.patch.object(plugin_list.subprocess, "run", return_value=done), \
                self.assertRaisesRegex(Refused, "gh auth refresh"), plugin_list.github_sign_in(ADDRESS):
            self.fail("it went on")


if __name__ == "__main__":
    unittest.main()
