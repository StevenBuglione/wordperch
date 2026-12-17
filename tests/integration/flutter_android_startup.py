"""Compare existing Android releases on an isolated API 36 emulator. No server or user state."""
import argparse
import json
import os
from pathlib import Path
import re
import secrets
import statistics
import subprocess
import tempfile
import time

from android_emulator import ROOT, emulator_app
from flutter_shipping import RELEASE, gradle, shipping

APP = "com.wordperch.app"
FLUTTER = ROOT / "apps/flutter/build/native/android/reader.apk"


def prepare(directory, builds):
    sdk = Path(os.environ.get("ANDROID_HOME", ROOT / ".android-sdk/libexec/android-sdk"))
    signer = sdk / "build-tools/36.0.0/apksigner"
    # Generated solely for the lifetime of this test. Never sign with the owner's identity.
    key = directory / "temporary.jks"
    env = dict(os.environ, TEST_PASSWORD=secrets.token_hex(18))
    subprocess.run(["keytool", "-genkeypair", "-keystore", key, "-alias", "fixture",
                    "-storepass:env", "TEST_PASSWORD", "-keypass:env", "TEST_PASSWORD",
                    "-keyalg", "RSA", "-validity", "1", "-dname", "CN=Local Fixture"],
                   env=env, check=True, capture_output=True)
    for name, apk in builds.items():
        subprocess.run([signer, "sign", "--ks", key, "--ks-pass", "env:TEST_PASSWORD",
                        "--out", directory / (name + ".apk"), apk], env=env, check=True)


def measure(adb, name, screens, apk):
    def shell(*args):
        return adb("shell", *args).decode(errors="replace")

    samples = []
    memory = []
    for i in range(6):
        try:
            report = shell("am", "start", "-S", "-W", "-n", APP + "/.MainActivity")
        except subprocess.CalledProcessError as failure:
            installed = bool(shell("pm", "path", APP).strip())
            crash = shell("logcat", "-b", "crash", "-d", "-t", "60")
            causes = re.findall(r"([\w.]+(?:Exception|Error)):", crash)
            raise AssertionError(f"{name} launch {i} failed. Installed={installed}, "
                                 f"exceptions={causes}, output={failure.output[:200]!r}") from failure
        timing = re.search(r"TotalTime:\s*(\d+)", report)
        if not timing or "LaunchState: COLD" not in report or "Status: ok" not in report:
            raise AssertionError(f"{name} did not start cold")
        time.sleep(3)
        if not shell("pidof", APP).strip():
            raise AssertionError(f"{name} exited after launch")
        usage = shell("dumpsys", "meminfo", APP)
        pss = re.search(r"TOTAL PSS:\s*(\d+)", usage)
        if not pss:
            raise AssertionError("Missing Android memory statistics")
        if i in (0, 5):
            if screens and i == 5:
                (screens / (name + ".png")).write_bytes(adb("exec-out", "screencap", "-p"))
            shell("uiautomator", "dump", "/data/local/tmp/cold.xml")
            xml = adb("exec-out", "cat", "/data/local/tmp/cold.xml")
            if b"books.example" not in xml and b"Server address" not in xml:
                raise AssertionError(f"{name} did not render the server field")
        if i:
            samples.append(int(timing[1]))
            memory.append(round(int(pss[1]) / 1024, 1))
    print(json.dumps(dict(client=name, apk_bytes=apk.stat().st_size, cold_ms=samples,
                          median_ms=statistics.median(samples), max_ms=max(samples),
                          median_pss_mib=statistics.median(memory))), flush=True)


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path)
    parser.add_argument("--compare-abi", action="store_true",
                        help="Also time the single-architecture x86_64 release on the same emulator")
    options = parser.parse_args()
    screens = options.screens
    if screens:
        screens.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        kotlin = shipping(directory)
        gradle(kotlin, ":apps:android:assembleRelease")
        builds = {"kotlin": kotlin / RELEASE, "flutter": FLUTTER}
        if options.compare_abi:
            builds["flutter-x64"] = FLUTTER.parent / "x86_64/reader.apk"
        prepare(directory, builds)
        with emulator_app(directory, tv=False, apk=directory / "kotlin.apk") as adb:
            measure(adb, "kotlin", screens, builds["kotlin"])
            for name, apk in builds.items():
                if name == "kotlin":
                    continue
                # Only remove this test's app from the AVD just created above.
                if b"Success" not in adb("uninstall", APP):
                    raise AssertionError("Could not clear the emulator fixture")
                if b"Success" not in adb("install", "--no-streaming", directory / (name + ".apk")):
                    raise AssertionError(f"Could not load the {name} release")
                measure(adb, name, screens, apk)


if __name__ == "__main__":
    run()
