"""Start a fresh, local Android test device and install the specified test package."""
from contextlib import contextmanager
import os
from pathlib import Path
import socket
import subprocess
import sys
import time
from uuid import uuid4

sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/dev"))
import silent  # noqa: E402,F401  Nothing started here can make a sound.

ROOT = Path(__file__).resolve().parents[2]


def free_pair():
    for port in range(5584, 5680, 2):
        with socket.socket() as console, socket.socket() as device:
            try:
                console.bind(("127.0.0.1", port))
                device.bind(("127.0.0.1", port + 1))
                return port
            except OSError:
                continue
    raise RuntimeError("No free emulator port pair")


@contextmanager
def emulator_app(tmp, *, tv, apk, tablet=False):
    if tv and tablet:
        raise ValueError("Choose one device class")
    image = "android-tv" if tv else "default"
    profile = "tv_1080p" if tv else "pixel_tablet" if tablet else "pixel_6"
    sdk = Path(os.environ.get("ANDROID_HOME", ROOT / ".android-sdk/libexec/android-sdk")).resolve()
    manager = next((sdk / "cmdline-tools").glob("*/bin/avdmanager"), None)
    if not manager or not apk.is_file():
        raise RuntimeError("Build the test APK and install Android SDK command line tools first")
    name = "Study" + uuid4().hex[:12]
    avd, home = tmp / "avd", tmp / "android"
    avd.mkdir()
    home.mkdir()
    env = dict(os.environ, ANDROID_HOME=str(sdk), ANDROID_SDK_ROOT=str(sdk),
               ANDROID_AVD_HOME=str(avd), ANDROID_EMULATOR_HOME=str(home))
    subprocess.run([manager, "create", "avd", "-n", name, "-k", f"system-images;android-36;{image};x86_64", "-d", profile],
                   env=env, input=b"no\n", stdout=subprocess.DEVNULL, check=True, timeout=45)
    port = free_pair()

    def adb(*args):
        return subprocess.check_output([sdk / "platform-tools/adb", "-s", f"emulator-{port}", *args],
                                       env=env, timeout=40, stderr=subprocess.DEVNULL)

    adb.port = port

    def ours():
        try:
            return name.encode() in adb("emu", "avd", "name").splitlines()
        except subprocess.SubprocessError:
            return False

    emulator = subprocess.Popen([sdk / "emulator/emulator", "@" + name, "-port", str(port),
                                 "-no-window", "-no-snapshot", "-no-audio", "-no-boot-anim", "-no-metrics",
                                 "-gpu", "swiftshader", "-cores", "4", "-memory", "3072"],
                                env=env, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + 150
        while time.monotonic() < deadline and emulator.poll() is None:
            try:
                if (ours() and adb("shell", "getprop", "sys.boot_completed").strip() == b"1"
                        and (b"android.hardware.type.television" if tv else b"android.hardware.touchscreen")
                        in adb("shell", "pm", "list", "features")):
                    break
            except subprocess.SubprocessError:
                pass  # ADB reconnects while Android boots.
            time.sleep(1)
        else:
            raise RuntimeError("Disposable Android emulator failed to boot")
        if b"Success" not in adb("install", "--no-streaming", apk):
            raise RuntimeError("Debug app installation failed")
        yield adb
    finally:
        if emulator.poll() is None:
            if ours():
                try:
                    adb("emu", "kill")
                except subprocess.SubprocessError:
                    pass
            else:
                emulator.terminate()
            try:
                emulator.wait(timeout=15)
            except subprocess.TimeoutExpired:
                emulator.kill()
                emulator.wait()
