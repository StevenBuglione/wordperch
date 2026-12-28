"""Start a fresh, local Android test device and install the specified test package."""
from contextlib import contextmanager
import os
from pathlib import Path
import re
import signal
import socket
import subprocess
import sys
import time
from uuid import uuid4

sys.path.append(str(Path(__file__).resolve().parents[2] / "tools/dev"))
import silent  # noqa: E402,F401  Nothing started here can make a sound.

ROOT = Path(__file__).resolve().parents[2]


THREADS = ROOT / "apps/flutter/build/native/threads.txt"
CARDS = ("nvidia[0-9]*", "dri/renderD*")


class EmulatorCrashed(RuntimeError):
    """The emulator's own process died, so the check says nothing about the app. No wait for the app catches this."""


def graphics(devices=Path("/dev")):
    """The emulator's graphics on this machine, as arguments: its graphics card where this account may use one.

    With software graphics, emulator 37.2.12 crashed when the TV app opened a book.
    """
    if any(os.access(card, os.R_OK | os.W_OK) for name in CARDS for card in devices.glob(name)):
        return "host", ("-gpu", "host", "-feature", "GuestAngle")
    return "swiftshader", ("-gpu", "swiftshader")


def ended(process):
    """How this process ended by itself, or None while it runs. Writing a large core dump can take a minute."""
    code = process.poll()
    if code is not None:
        return signal.Signals(-code).name if code < 0 else f"exit code {code}"
    try:
        status = Path(f"/proc/{process.pid}/status").read_text()
    except OSError:
        return None
    return "a crash" if "CoreDumping:\t1" in status else None


def emulator_froze(threads):
    """Whether Android's drawing thread waits for the emulator's graphics, the sign in docs/contributing/phone-screens.md."""
    drawing = next((part for part in re.split(r'\n(?=")', threads) if part.startswith('"RenderThread"')), "")
    return all(name in drawing for name in ("qemu_pipe_read", "vkQueueWaitIdle", "vkQueueSubmit"))


def keep_threads(adb):
    """Saves what the app's threads wait for and Android's own report. Both are gone once the emulator is deleted."""
    def ask(*words):
        try:
            return adb(*words).decode(errors="replace")
        except (subprocess.SubprocessError, EmulatorCrashed) as lost:
            return f"No answer: {lost}\n"

    ask("root")
    time.sleep(2)
    looks = []
    for _ in range(2):
        looks.append(ask("shell", "debuggerd -b $(pidof $(pm list packages com.wordperch | cut -d: -f2))"))
        time.sleep(1)
    THREADS.parent.mkdir(parents=True, exist_ok=True)
    THREADS.write_text("\n\n".join([*looks, ask("shell", "dumpsys activity lastanr; cat /data/anr/anr_* 2>/dev/null")]))
    if all(map(emulator_froze, looks)):
        print("The emulator's graphics stopped answering, so the app stood still. That isn't the app's fault.", flush=True)
    print(f"The app's threads: {THREADS}", flush=True)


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
    mode, chosen = graphics()
    print(f"Android emulator graphics: {mode}", flush=True)
    if mode == "host":
        for screen in ("DISPLAY", "WAYLAND_DISPLAY"):
            env.pop(screen, None)  # It draws on the card without a window.
    subprocess.run([manager, "create", "avd", "-n", name, "-k", f"system-images;android-36;{image};x86_64", "-d", profile],
                   env=env, input=b"no\n", stdout=subprocess.DEVNULL, check=True, timeout=45)
    port = free_pair()

    emulator = None

    def alive():
        if emulator and (how := ended(emulator)):
            raise EmulatorCrashed(f"The Android emulator itself stopped ({how}, {mode} graphics). This isn't the app's fault")

    def adb(*args):
        try:
            return subprocess.check_output([sdk / "platform-tools/adb", "-s", f"emulator-{port}", *args],
                                           env=env, timeout=40, stderr=subprocess.DEVNULL)
        except subprocess.SubprocessError:
            alive()
            raise

    adb.port = port

    def ours():
        try:
            return name.encode() in adb("emu", "avd", "name").splitlines()
        except subprocess.SubprocessError:
            return False

    emulator = subprocess.Popen([sdk / "emulator/emulator", "@" + name, "-port", str(port),
                                 "-no-window", "-no-snapshot", "-no-audio", "-no-boot-anim", "-no-metrics",
                                 *chosen, "-cores", "4", "-memory", "3072"],
                                env=env, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + 150
        while time.monotonic() < deadline:
            alive()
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
        try:
            yield adb
        except Exception:
            alive()
            keep_threads(adb)
            raise
    finally:
        if emulator.poll() is None:
            try:
                if ours():
                    adb("emu", "kill")
                else:
                    emulator.terminate()
            except (subprocess.SubprocessError, EmulatorCrashed):
                pass
            try:
                emulator.wait(timeout=15)
            except subprocess.TimeoutExpired:
                emulator.kill()
                emulator.wait()
