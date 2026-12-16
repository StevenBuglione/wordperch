"""Exercise a signed TV replacement with a synthetic display, temporary keys and no physical TV."""
import argparse
from pathlib import Path
import os
import re
import shutil
import subprocess
import tempfile
import time
from urllib.parse import urlsplit

from android_emulator import ROOT, emulator_app
from flutter_android_startup import prepare
from flutter_android_update import Replacement
from flutter_contract import reading_server
from flutter_native import NATIVE
from tv_study import Remote


def packages(folder, single_abi):
    # Kotlin's household variant is release-mode with the Android debug signing
    # configuration. Give Gradle a disposable Android user directory, then sign
    # all replacements under the same one-time certificate.
    source = ROOT / "apps/android/build/outputs/apk/household/android-household.apk"
    gradle = "tools/dev/gradlew" if Path("/etc/NIXOS").exists() else "./gradlew"
    android = folder / "sdk-home"
    android.mkdir()
    release = NATIVE / "tv-household"
    if single_abi:
        release /= "x86_64"
    builds = {"flutter": release / "reader.apk"}
    for version, name in [(200, "original"), (202, "rollback")]:
        subprocess.run([gradle, "--console=plain", f"-PwordperchBuild={version}",
                        ":apps:android:assembleHousehold", "--no-build-cache"],
                       cwd=ROOT, env=dict(os.environ, ANDROID_USER_HOME=str(android)), check=True)
        builds[name] = folder / (name + "-source.apk")
        shutil.copy2(source, builds[name])
    prepare(folder, builds)


def verify(folder):
    with reading_server(flutter=True) as (wp, book), emulator_app(
            folder, tv=True, apk=folder / "original.apk") as adb:
        client = Replacement(adb, folder)
        identity = client.check(200)
        assert re.fullmatch(rb"package:com\.wordperch\.app uid:\d+", identity)
        _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        tv = Remote(adb, None)
        tv.pair(str(urlsplit(wp.origin).port), wp, reader)
        tv.wait("paired home", lambda items: "The Lantern" in items)
        devices, _ = wp.request("devices", session=reader)
        original, = devices
        print("Kotlin 200 paired with synthetic display", flush=True)
        client.launch(folder / "flutter.apk")
        assert client.check(201) == identity
        client.wait("Start reading")
        client.keys("DPAD_DOWN", "DPAD_CENTER")
        client.wait("Select for controls", r"(?s).*Select for controls.*")
        client.keys("DPAD_RIGHT")
        time.sleep(.6)
        client.keys("BACK")
        client.wait("Continue reading")
        client.launch()
        client.wait("Continue reading")
        displays, _ = wp.request("devices", session=reader)
        assert [item["id"] for item in displays] == [original["id"]]
        edition, _ = wp.request(f"books/{book}/prepare", method="POST", session=reader)
        url = f"editions/{edition['editionId']}/progress"
        position, _ = wp.request(url, session=reader)
        assert position["offset"] > 0
        print("Flutter 201 reused the display, turned a page and resumed after restart", flush=True)
        client.launch(folder / "rollback.apk")
        assert client.check(202) == identity
        # The Kotlin cookie jar was cleared after protected import. The original
        # app must remember its server and ask for a new display approval.
        code = re.compile("[A-Z0-9]{4} [A-Z0-9]{4}")
        tv.wait("new display approval", lambda items: any(map(code.fullmatch, items)))
        assert wp.request(url, session=reader)[0] == position
        print("Kotlin 202 kept the UID, requested approval and preserved the saved position", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--single-abi", action="store_true",
                        help="Use the x86_64-only Flutter APK on the x86_64 TV emulator")
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        directory = Path(work)
        packages(directory, options.single_abi)
        verify(directory)
