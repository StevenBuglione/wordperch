"""Replace signed release APKs on a fresh AVD without uninstalls, downgrade flags or a server."""
import base64
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from xml.etree import ElementTree

from android_emulator import APK, ROOT, emulator_app
from flutter_android_startup import APP, BUILDS, prepare
from flutter_native import Device

PREFS = {"ui.language": "es", "a11y.solid": "on", "reader.focusWpm": "400",
         "reader.mode.fixture.lantern": "focus", "reader.hyphens": "on", "reader.indent": "medium"}
FILE = "shared_prefs/wordperch.xml"


def build(directory):
    # Copy before rebuilding the Kotlin app with its rollback version code.
    packages = {}

    def stage(name, source):
        packages[name] = directory / (name + "-source.apk")
        shutil.copyfile(source, packages[name])

    for version, name, debug in ((200, "kotlin", "seed"), (202, "rollback", "inspect")):
        gradle = "tools/dev/gradlew" if Path("/etc/NIXOS").exists() else "./gradlew"
        subprocess.run([gradle, f"-PwordperchBuild={version}", ":apps:android:assembleDebug",
                        ":apps:android:assembleRelease"], cwd=ROOT, check=True)
        stage(name, BUILDS["kotlin"])
        stage(debug, APK)
    subprocess.run(["tools/dev/flutter-native", "android"], cwd=ROOT, check=True,
                   env=dict(os.environ, WORDPERCH_BUILD_NUMBER="201"))
    packages["flutter"] = BUILDS["flutter"]
    prepare(directory, packages)


class Replacement(Device):
    def __init__(self, adb, directory):
        self.adb, self.app, self.directory = adb, APP, directory

    def check(self, version, debug=False):
        package = self.shell("dumpsys", "package", APP).decode()
        if not re.search(rf"\bversionCode={version}\b", package):
            raise AssertionError(f"Expected build {version}")
        if debug != bool(re.search(r"\bDEBUGGABLE\b", package)):
            raise AssertionError(f"Build {version} has unexpected debugging flags")
        return self.shell("cmd", "package", "list", "packages", "-U", APP).strip()

    def verify(self):
        identity = self.check(200, debug=True)
        if not re.fullmatch(rb"package:com\.wordperch\.app uid:\d+", identity):
            raise AssertionError("Missing or ambiguous package identity")
        # A debug harness only seeds and reads the generated fixture. The three
        # launches in between use unmodified release manifests and binaries.
        root = ElementTree.Element("map")
        for key, value in PREFS.items():
            ElementTree.SubElement(root, "string", name=key).text = value
        data = base64.b64encode(ElementTree.tostring(root)).decode()
        self.shell("run-as", APP, "mkdir", "-p", "shared_prefs")
        self.shell("run-as", APP, "sh", "-c", f"'test ! -e {FILE} && echo {data} | base64 -d > {FILE}'")
        for name, version in (("kotlin", 200), ("flutter", 201), ("rollback", 202)):
            self.launch(self.directory / (name + ".apk"))
            if self.check(version) != identity:
                raise AssertionError("Package UID changed")
            self.wait("Conéctate a tu servidor")
            self.tap("Continuar")
            self.wait("Spanish validation", r"(?s).*Escribe la dirección de tu servidor, por ejemplo.*")
            print(f"{name} {version} verified release, UID, language and empty address validation", flush=True)
        self.shell("am", "force-stop", APP)
        if b"Success" not in self.adb("install", "--no-streaming", "-r", self.directory / "inspect.apk"):
            raise AssertionError("Could not inspect disposable preferences")
        if self.check(202, debug=True) != identity:
            raise AssertionError("Inspection package UID changed")
        prefs = ElementTree.fromstring(self.shell("run-as", APP, "cat", FILE))
        for key, value in PREFS.items():
            if prefs.findtext(f"string[@name='{key}']") != value:
                raise AssertionError(f"Lost {key} after rollback")
        print("Android preserved all seeded settings after rollback")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        build(directory)
        with emulator_app(directory, tv=False, apk=directory / "seed.apk") as adb:
            Replacement(adb, directory).verify()
