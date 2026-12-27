#!/usr/bin/env python3
"""A bundle carries the licence of everything in it, and isn't made without (#347)."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401
import json
from pathlib import Path
import re
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import licences  # noqa: E402

LIBRARIES = licences.parts()["library"]
PACKAGES = {name: {"version": one["version"], "urls": [f"https://example.org/{name}.tar.gz"], "hash": "sha256-A", "patches": ["a.patch"]}
            for name, one in LIBRARIES.items()} | {"nixpkgs": "0" * 40}
SHIPPED = ["ld-linux-aarch64.so.1", "libabsl_base.so.2608.0.0", "libbrotlidec.so.1", "libbz2.so.1", "libc.so.6", "libfreetype.so.6",
           "libgcc_s.so.1", "libglib-2.0.so.0", "libgraphite2.so.3", "libharfbuzz.so.0", "libhwy.so.1", "libicuuc.so.78",
           "libjpeg.so.62", "liblcms2.so.2", "libopenjp2.so.7", "libpcre2-8.so.0", "libpdfium.so", "libpng16.so.16", "libstdc++.so.6",
           "libyuv.so", "libz.so.1"]


class Folder(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.root = Path(held.name)

    def put(self, path, words="x"):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(words)
        return file


class Libraries(Folder):
    def setUp(self):
        super().setUp()
        for name in SHIPPED:
            self.put(name)

    def test_each_library_is_named_with_its_licence(self):
        words = licences.libraries(PACKAGES, self.root)
        for name in SHIPPED:
            self.assertIn(f"\nfile: {name}\n", words)
        self.assertEqual(1, words.count("GNU LESSER GENERAL PUBLIC LICENSE\n                       Version 2.1"))
        self.assertIn("GCC RUNTIME LIBRARY EXCEPTION", words)

    def test_a_library_nobody_recorded_stops_the_build(self):
        self.put("libsurprise.so.1")
        with self.assertRaisesRegex(licences.Missing, "libsurprise.so.1"):
            licences.libraries(PACKAGES, self.root)

    def test_another_version_has_to_be_read_first(self):
        with self.assertRaisesRegex(licences.Missing, "glib is now 9.9"):
            licences.libraries(PACKAGES | {"glib": PACKAGES["glib"] | {"version": "9.9"}}, self.root)

    def test_every_recorded_text_is_there(self):
        for name, one in LIBRARIES.items():
            for each in one["texts"]:
                self.assertGreater(len(licences.text(each)), 400, f"{name}: {each}")


class Sources(unittest.TestCase):
    def test_the_gnu_parts_say_where_their_source_and_changes_are(self):
        words = licences.sources(PACKAGES, "1.2.3")
        self.assertIn("wordperch-1.2.3-sources.tar", words)
        gnu = [name for name, one in LIBRARIES.items() if "GPL" in one["licence"]]
        self.assertEqual({"gcc", "glib", "glibc", "graphite2"}, set(gnu))
        for name in gnu:
            self.assertTrue(LIBRARIES[name]["source"], name)
            self.assertIn(f"https://example.org/{name}.tar.gz", words)
        self.assertIn(f"nixpkgs/blob/{'0' * 40}/a.patch", words)

    def test_an_address_people_cant_open_stops_the_build(self):
        with self.assertRaisesRegex(licences.Missing, "an address people can open"):
            licences.sources(PACKAGES | {"glib": PACKAGES["glib"] | {"urls": ["mirror://other/glib"]}}, "1")


class Archive(Folder):
    GNU = ("gcc", "glib", "glibc", "graphite2")

    def setUp(self):
        super().setUp()
        for name in self.GNU:
            self.put(f"sources/{name}/{name}.tar.xz", name)
        self.put("sources/glibc/patches/a.patch")
        self.out = self.root / "out.tar"

    def pack(self, **more):
        licences.archive(self.root / "sources", "1.2.3", self.out, **more)
        return self.out.read_bytes()

    def test_it_holds_every_promised_source_and_is_the_same_each_time(self):
        with patch.object(licences, "unsettled", list):
            self.assertEqual(self.pack(), self.pack())
        with tarfile.open(self.out) as packed:
            names = packed.getnames()
        self.assertEqual([f"wordperch-1.2.3-sources/{name}/{name}.tar.xz" for name in self.GNU],
                         [name for name in names if name.endswith(".xz")])
        self.assertIn("wordperch-1.2.3-sources/glibc/patches/a.patch", names)

    def test_a_source_that_is_missing_or_empty_stops_it(self):
        self.put("sources/glibc/glibc.tar.xz", "")
        (self.root / "sources/glibc/patches/a.patch").unlink()
        with self.assertRaisesRegex(licences.Missing, "glibc is missing or empty"):
            self.pack(draft=True)
        self.put("sources/zlib/zlib.tar.xz")
        with self.assertRaisesRegex(licences.Missing, "not gcc, glib, glibc, graphite2, zlib"):
            self.pack(draft=True)

    def test_an_older_text_or_a_missing_copyright_line_keeps_it_from_being_published(self):
        library = {"glibc": {"version": "2.44", "read": "2.39"}, "zlib": {"version": "1", "read": "1"}, "icu": {"version": "7"}}
        followed = f"About\n{licences.RULE}\nOne - https://a\nCopyright (c) 2025 A\n{licences.RULE}\nTwo - https://b\nThe copyright notice\n"
        with patch.object(licences, "parts", lambda: {"library": library}), patch.object(licences, "text", lambda _: followed):
            self.assertEqual(["the licence text of glibc is from 2.39, and the bundle has 2.44",
                              "Two has no copyright line in tools/licences/texts/followed.txt"], licences.unsettled())
            with self.assertRaisesRegex(licences.Missing, "can't be published yet"):
                self.pack()


class Crates(Folder):
    def crate(self, name, licence, files, **more):
        for path, words in files.items():
            self.put(f"{name}/{path}", words)
        return {"name": name, "version": "1.0.0", "source": "registry", "license": licence, "authors": ["A Person <a@example.org>"],
                "repository": f"https://example.org/{name}", "manifest_path": str(self.put(f"{name}/Cargo.toml"))} | more

    def collect(self, *crates, borrowed=()):
        tree = "\n".join(f"{one['name']} v{one['version']}" for one in crates)
        return licences.crates("Title", tree, json.dumps({"packages": crates}), dict(borrowed))

    def test_a_crate_brings_its_own_text_and_those_of_code_inside_it(self):
        words = self.collect(self.crate("zip", "MIT", {"LICENSE": "Copyright Zip", "vendor/c/COPYING": "Copyright C"}))
        for expected in ("zip 1.0.0 - MIT - https://crates.io/crates/zip/1.0.0 - by A Person\n", "Copyright Zip", "Copyright C"):
            self.assertIn(expected, words)

    def test_a_missing_text_is_the_standard_one_only_where_that_names_nobody(self):
        self.assertIn("END OF TERMS AND CONDITIONS", self.collect(self.crate("a", "MIT OR Apache-2.0", {})))
        self.assertIn("Mozilla Public License", self.collect(self.crate("b", "MPL-2.0", {})))
        for licence in ("MIT", "BSD-3-Clause", None):
            with self.assertRaisesRegex(licences.Missing, "c 1.0.0 .* without a licence text"):
                self.collect(self.crate("c", licence, {"LICENSE": " \n"}))

    def test_a_crate_borrows_only_from_its_own_project(self):
        one = self.crate("one", "BSD-3-Clause", {}, repository="https://example.org/both")
        two = self.crate("two", "BSD-3-Clause", {"LICENSE": "Copyright Both"}, repository="https://example.org/both")
        self.assertIn("Copyright Both", self.collect(one, two, borrowed={"one": "two"}.items()))
        with self.assertRaises(licences.Missing):
            self.collect(one, two | {"repository": "https://example.org/other"}, borrowed={"one": "two"}.items())

    def test_our_own_crates_are_left_out(self):
        ours = self.crate("wordperch-x", "MIT", {}, source=None)
        self.assertNotIn("wordperch-x", self.collect(ours, self.crate("zip", "MIT", {"LICENSE": "Copyright Zip"})))


class Reader(Folder):
    def test_a_flutter_package_without_a_licence_stops_the_build(self):
        listed = {"flutterRoot": (self.root / "sdk").as_uri(), "packages": [
            {"name": "ours", "rootUri": "../"}, {"name": "flutter", "rootUri": (self.root / "sdk/packages/flutter").as_uri()},
            {"name": "bidi", "rootUri": (self.root / "cache/bidi").as_uri()}]}
        self.put("stage/.dart_tool/package_config.json", json.dumps(listed))
        with self.assertRaisesRegex(licences.Missing, "bidi"):
            licences.reader(self.root / "stage")
        self.put("cache/bidi/LICENSE", "Copyright Bidi")
        licences.reader(self.root / "stage")


class Assets(unittest.TestCase):
    """What the app names in its pubspec, before anything is built."""

    def shipped(self):
        app = licences.HERE.parents[1] / "apps/flutter"
        words = (app / "pubspec.yaml").read_text().partition("\nflutter:\n")[2]
        named = re.findall(r"^\s*- (?:asset: )?((?:assets|shaders)/\S*)$", words, re.M)
        self.assertTrue({"assets/", "assets/inter.ttf", "shaders/glass.frag"} <= set(named), named)
        for name in named:
            self.assertTrue((app / name).exists(), name)
            found = sorted((app / name).iterdir()) if name.endswith("/") else [app / name]
            # tools/dev/flutter-reader leaves the review's pictures out.
            yield from (file.relative_to(app).as_posix() for file in found
                        if file.is_file() and not (name == "assets/" and file.suffix == ".jpg"))

    def test_every_asset_has_a_rule(self):
        rules = licences.parts()["notices"]
        paths = [f"web/assets/{path}" for path in self.shipped()]
        self.assertEqual([], [path for path in paths if licences.rule_of(path, rules) is None])

    def test_the_bundle_takes_out_what_the_web_check_skips(self):
        bundle = (licences.HERE.parent / "release/bundle").read_text()
        self.assertEqual(sorted(licences.LEFT_OUT), sorted(re.findall(r"-name '([^']+)'", bundle)))


class Web(Folder):
    def test_a_built_reader_needs_a_rule_for_every_file(self):
        for path in ("index.html", "main.dart.js", "main.dart.js.map", "canvaskit/wimp.wasm", "assets/assets/quiet.ogg"):
            self.put(path)
        licences.web(self.root)
        self.put("assets/assets/loud.ogg")
        with self.assertRaisesRegex(licences.Missing, "^web/assets/assets/loud.ogg is in no part"):
            licences.web(self.root)


class Bundle(Folder):
    def setUp(self):
        super().setUp()
        licences.held.cache_clear()
        for rule in licences.parts()["notices"]:
            for path in rule["by"]:
                self.put(path.replace("*", "one"), "Copyright")
            for path in rule["files"]:
                self.put(path.replace("*", "some"))
        self.put("lib/pdfium/libz.so.1")
        self.put("share/wordperch/licences/pdfium.txt", "zlib\nfile: some\nfile: libz.so.1\nCopyright")

    def refused(self, words):
        licences.held.cache_clear()
        with self.assertRaisesRegex(licences.Missing, words):
            licences.check(self.root)

    def test_a_whole_bundle_passes(self):
        licences.check(self.root)

    def test_each_notice_is_needed(self):
        for notice in sorted({path for rule in licences.parts()["notices"] for path in rule["by"]}):
            with self.subTest(notice):
                file = self.root / notice.replace("*", "one")
                words = file.read_text()
                file.write_text("\n")
                self.refused("needs")
                file.unlink()
                self.refused("needs")
                file.write_text(words)
        licences.held.cache_clear()
        licences.check(self.root)

    def test_a_file_without_a_rule_is_refused(self):
        for path in ("libexec/wordperch/extra", "web/assets/assets/other.ttf", "web/assets/assets/picture.png", "lib/other.so"):
            with self.subTest(path):
                file = self.put(path)
                self.refused(f"{path} is in no part")
                file.unlink()

    def test_a_library_the_notices_dont_name_is_refused(self):
        self.put("lib/pdfium/libnew.so.1")
        self.refused("doesn't name lib/pdfium/libnew.so.1")


if __name__ == "__main__":
    unittest.main()
