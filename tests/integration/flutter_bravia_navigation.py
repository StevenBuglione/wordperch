"""Optional BRAVIA UI check. Invoke through flutter_bravia.py with its install guard."""
import re
import time
from xml.etree import ElementTree


def navigate(adb, app, allow_wake, *, replace=None):
    from flutter_contract import reading_server
    with reading_server(flutter=True) as (wp, book):
        if not re.fullmatch(r"http://127[.]0[.]0[.]1:[0-9]+", wp.origin):
            raise SystemExit("Expected a disposable local fixture.")
        port = "tcp:" + wp.origin.split(":")[-1]
        adb("reverse", "--no-rebind", port, port)
        try:
            exercise(adb, app, wp, book, allow_wake, replace=replace)
        finally:
            adb("reverse", "--remove", port)


def has_focus(shell, name):
    return any("mFocusedApp=" in line and name in line
               for line in shell("dumpsys", "activity", "activities").splitlines())


def no_playback(shell):
    return not re.search(r"PlaybackState \{state=(?:3\b|PLAYING|BUFFERING|6\b)",
                         shell("dumpsys", "media_session"))


def idle_launcher(shell, allow_wake):
    power = shell("dumpsys", "power")
    standby = "mWakefulness=Asleep" in power
    if not (standby and allow_wake or "mWakefulness=Awake" in power):
        raise SystemExit("TV is not awake. The default check never wakes a display.")
    if not has_focus(shell, "launcher") or not no_playback(shell):
        raise SystemExit("TV is in use or not on its launcher.")
    return standby


def exercise(adb, app, wp, book, allow_wake, *, replace=None):
    def shell(*args):
        return adb("shell", *args)

    def focused(name):
        return has_focus(shell, name)

    def idle():
        return no_playback(shell)

    def check():
        if not focused(app + "/") or not idle():
            raise SystemExit("Stopped because the preview lost focus or media started.")

    def wait(label, pattern=None, *, field=False):
        deadline = time.monotonic() + 37
        while time.monotonic() < deadline:
            check()
            if field:
                ime = shell("dumpsys", "input_method")
                if re.search(r"(?i)inputShown=true", ime) and app in ime:
                    return
            dump = adb("shell", "-tt", "uiautomator", "dump", "/dev/tty")
            end = dump.find("</hierarchy>")
            if end >= 0:
                try:
                    tree = ElementTree.fromstring(dump[:end + len("</hierarchy>")])
                except ElementTree.ParseError:
                    continue
                for node in tree.iter("node"):
                    if node.get("package") != app:
                        continue
                    if field:
                        if node.get("focused") == "true" and node.get("class") == "android.widget.EditText":
                            return
                        continue
                    for value in (node.get("text"), node.get("content-desc")):
                        if value and (re.fullmatch(pattern, value) if pattern else value == label):
                            return value
            time.sleep(.5)
        raise SystemExit("BRAVIA did not reach " + label)

    def key(button):
        check()
        shell("input", "keyevent", button)
        time.sleep(.6)

    def launch():
        if not focused("launcher") or not idle() or "mWakefulness=Awake" not in shell("dumpsys", "power"):
            raise SystemExit("TV is not idle on the launcher.")
        launch = shell("am", "start", "-W", "-n", app + "/com.wordperch.app.MainActivity")
        timing = re.search(r"TotalTime:\s*(\d+)", launch)
        if timing and "LaunchState: COLD" in launch:
            print(f"TV cold Activity draw {timing[1]} ms", flush=True)

    def relaunch(version=None):
        check()
        shell("am", "force-stop", app)
        time.sleep(2)
        if version is not None:
            if not focused("launcher") or not idle():
                raise SystemExit("TV is no longer on its idle launcher.")
            replace(version)
        launch()

    def approve(code, reader):
        payload = {"code": code.replace(" ", "")}
        candidate, _ = wp.request("pairings/review", body=payload, session=reader)
        wp.request("pairings/" + candidate["id"] + "/approve", body=payload, session=reader, status=204)

    def displays():
        return {d["id"] for d in wp.request("devices", session=reader)[0]}

    def position():
        edition, _ = wp.request(f"books/{book}/prepare", method="POST", session=reader)
        return wp.request(f"editions/{edition['editionId']}/progress", session=reader)[0]

    standby = idle_launcher(shell, allow_wake)

    try:
        if standby:
            shell("input", "keyevent", "WAKEUP")
            time.sleep(4)
        launch()
        wait("Connect to your server")
        print("Preview launched and accessible", flush=True)
        key("DPAD_DOWN")
        if replace:
            key("DPAD_UP")
        key("DPAD_CENTER")
        wait("server address focus", field=True)
        check()
        shell("input", "text", wp.origin)
        if replace:
            key("BACK")
        wait("local server field", re.escape(wp.origin))
        if replace:
            key("DPAD_DOWN")
            key("DPAD_CENTER")
        else:
            key("ENTER")
        kotlin_code = r"[A-Z0-9]{4} [A-Z0-9]{4}"
        code = wait("pairing code", kotlin_code if replace else r"[A-Z0-9]{8}")
        _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
        approve(code, reader)
        if replace:
            wait("The Lantern")
            original, = displays()
            print("Kotlin 200 approved on the disposable server", flush=True)
            relaunch(201)
        wait("Start reading")
        print("Disposable TV pairing verified", flush=True)
        key("DPAD_DOWN")
        key("DPAD_CENTER")
        wait("Select for controls", r"(?s).*Select for controls.*")
        key("DPAD_RIGHT")
        time.sleep(.8)
        key("BACK")
        wait("Continue reading")
        progress = position()
        if progress["offset"] <= 0:
            raise SystemExit("TV did not save a page turn.")
        print("D-pad reading, saved progress and return to Home verified", flush=True)
        if replace:
            relaunch()
            wait("Continue reading")
            if displays() != {original} or position() != progress:
                raise SystemExit("Restart changed the paired display or reading position.")
            print("Flutter 201 reused the display and retained progress after restart", flush=True)
            relaunch(202)
            code = wait("new approval after rollback", kotlin_code)
            if position() != progress:
                raise SystemExit("Rollback changed the reading position.")
            # Invalidate only the first synthetic display. A stale encrypted
            # session cannot satisfy the second upgrade with that cookie.
            wp.request("devices/" + original, session=reader, method="DELETE", status=204)
            approve(code, reader)
            wait("The Lantern")
            renewed, = displays() - {original}
            print("Kotlin 202 required fresh approval and kept the saved position", flush=True)
            relaunch(203)
            wait("Continue reading")
            if renewed not in displays() or position() != progress:
                raise SystemExit("Re-upgrade lost the newly paired display or position.")
            print("Flutter 203 resumed with the new approval after revocation of the first", flush=True)
    finally:
        if focused(app + "/"):
            shell("am", "force-stop", app)
            time.sleep(2)
        if standby and focused("launcher") and idle():
            shell("input", "keyevent", "SLEEP")
            time.sleep(2)
            if "mWakefulness=Asleep" not in shell("dumpsys", "power"):
                raise SystemExit("Check TV standby state.")
            print("TV returned to standby", flush=True)
