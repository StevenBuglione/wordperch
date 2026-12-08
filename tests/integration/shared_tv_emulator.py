"""Run the production display page in a debug Android TV WebView against disposable Kavita."""
import json
import os
import re
import socket
import subprocess
from time import monotonic, sleep
from urllib.parse import urlsplit
from urllib.request import urlopen
from uuid import uuid4
from xml.etree import ElementTree

import kavita_contract as fixture


def _webview_texts(adb, package):
    """Fallback for Android 12 Compose AndroidView WebViews omitted from uiautomator dumps."""
    pid_out = subprocess.run([*adb, "shell", "pidof", package], capture_output=True, text=True, timeout=5)
    pid = pid_out.stdout.strip().split()[0] if pid_out.returncode == 0 and pid_out.stdout.strip() else ""
    if not pid:
        return []
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        local_port = probe.getsockname()[1]
    try:
        subprocess.run([*adb, "forward", f"tcp:{local_port}", f"localabstract:webview_devtools_remote_{pid}"],
                       check=True, capture_output=True, timeout=5)
        with urlopen(f"http://127.0.0.1:{local_port}/json", timeout=3) as resp:
            targets = json.loads(resp.read().decode("utf-8"))
        ws_url = next((t.get("webSocketDebuggerUrl") for t in targets if t.get("type") == "page"), None)
        if not ws_url:
            return []
        # Minimal single-frame CDP Runtime.evaluate over Node (already installed for Playwright).
        script = (
            "const ws = new WebSocket(process.argv[1]);"
            "ws.onopen = () => ws.send(JSON.stringify({id:1,method:'Runtime.evaluate',params:{expression:'document.body?document.body.innerText:\"\"',returnByValue:true}}));"
            "ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id===1) { console.log(m.result?.result?.value||''); ws.close(); process.exit(0); } };"
            "ws.onerror = () => process.exit(1);"
            "setTimeout(() => process.exit(1), 4000);"
        )
        res = subprocess.run(["node", "-e", script, ws_url], capture_output=True, text=True, timeout=6)
        if res.returncode != 0:
            return []
        parts = []
        for line in res.stdout.splitlines():
            trimmed = line.strip()
            if trimmed:
                parts.append(trimmed)
                if "·" in trimmed:
                    parts.extend(piece.strip() for piece in trimmed.split("·") if piece.strip())
        return parts
    except Exception:
        return []
    finally:
        subprocess.run([*adb, "forward", "--remove", f"tcp:{local_port}"], capture_output=True, timeout=5)


def check(wp, edition, reader):
    serial = os.environ["WORDPERCH_TEST_EMULATOR"]
    allow_physical = os.environ.get("WORDPERCH_TEST_PHYSICAL_TV") == "1"
    if not allow_physical and not re.fullmatch(r"emulator-[0-9]+", serial):
        raise ValueError("Use an Android emulator serial (emulator-<port>) or set WORDPERCH_TEST_PHYSICAL_TV=1.")
    adb = [os.environ.get("WORDPERCH_TEST_ADB", "adb"), "-s", serial]
    origin = wp.origin
    port = "tcp:" + str(urlsplit(origin).port)
    package = "com.wordperch.tv"

    def android(*args):
        return subprocess.check_output([*adb, *args], text=True, timeout=15)

    def visible(pattern):
        deadline = monotonic() + 24
        while monotonic() < deadline:
            for label in _webview_texts(adb, package):
                if re.fullmatch(pattern, label):
                    return label
            if not allow_physical:
                filename = "/sdcard/wordperch-display-test.xml"
                dumped = android("shell", "uiautomator", "dump", filename)
                if "dumped to" in dumped:
                    root = ElementTree.fromstring(android("exec-out", "cat", filename))
                    for node in root.iter("node"):
                        for key in ("text", "content-desc"):
                            label = node.get(key, "")
                            if re.fullmatch(pattern, label):
                                return label
            sleep(.15)
        raise AssertionError(f"TV WebView did not show {pattern}")

    def key(value):
        android("shell", "input", "keyevent", value)

    def open_tv():
        result = android("shell", "am", "start", "-W", "-n", package + "/.MainActivity", "--es", "testDisplay", origin)
        if "Status: ok" not in result:
            raise AssertionError(result)
        focus = android("shell", "dumpsys", "window")
        if not any(package in line for line in focus.splitlines() if "mCurrentFocus=" in line):
            # The emulator launcher sometimes retains focus after the first cold start.
            result = android("shell", "am", "start", "-W", "-n", package + "/.MainActivity", "--es", "testDisplay", origin)
            if "Status: ok" not in result:
                raise AssertionError(result)

    # Use the same APK and pairing state for the reconnect. This isolated emulator uses a new fixture origin.
    android("reverse", port, port)
    try:
        android("shell", "am", "force-stop", package)
        open_tv()
        visible("Start pairing")
        key("KEYCODE_DPAD_CENTER")
        code = visible("[23456789BCDFGHJKMNPQRSTVWXYZ]{8}")
        review, _ = wp.request("pairings/review", session=reader, body={"code": code})
        wp.request(f"pairings/{review['id']}/approve", session=reader, body={"code": code}, status=204)
        visible("Display connected")
        session = f"editions/{edition}/shared-reading"
        bookmark = f"editions/{edition}/progress"
        evidence = f"editions/{edition}/read-ranges?href=chapter-1.xhtml"
        before = wp.request(evidence, session=reader)[0]["ranges"]
        state, _ = wp.request(session, session=reader, body={
            "deviceId": review["id"], "href": "chapter-1.xhtml", "offset": 4, "wpm": 60,
        })

        def web(action, **kwargs):
            state, _ = wp.request(session, session=reader)
            return wp.request(session + "/commands", session=reader, body={
                "epoch": state["epoch"], "revision": state["revision"], "operationId": str(uuid4()),
                "action": action, **kwargs,
            })[0]["snapshot"]

        def await_state(**expected):
            deadline = monotonic() + 12
            while monotonic() < deadline:
                value, _ = wp.request(session, session=reader)
                if all(value[key] == result for key, result in expected.items()):
                    return value
                sleep(.15)
            raise AssertionError(f"TV command did not produce the expected state: {expected}")

        assert state["writer"] == "web"
        visible("Web has control")
        web("offer", offset=4)
        visible("Take control on TV")
        key("KEYCODE_DPAD_CENTER")
        picked = await_state(writer="tv", playing=False)
        assert picked["offset"] == 4
        android("shell", "am", "force-stop", package)
        open_tv()
        visible("Play shared reading")
        key("KEYCODE_DPAD_CENTER")
        await_state(writer="tv", playing=True)
        blocked, _ = wp.request(session, session=reader, method="DELETE", status=409)
        assert blocked["code"] == "shared_writer_busy"
        sleep(3.5)
        key("KEYCODE_DPAD_CENTER")
        paused = await_state(writer="tv", playing=False)
        assert paused["offset"] > 4, paused
        assert wp.request(bookmark, session=reader)[0]["offset"] == paused["offset"]
        after = wp.request(evidence, session=reader)[0]["ranges"]
        assert after != before and any(item["end"] >= paused["offset"] for item in after), (before, after, paused)
        visible("Hand off to web")
        key("KEYCODE_DPAD_RIGHT")
        key("KEYCODE_DPAD_CENTER")
        offered = await_state(pending="web")
        assert offered["offset"] == paused["offset"]
        accepted = web("accept")
        assert accepted["offset"] == paused["offset"] and accepted["epoch"] != picked["epoch"]
        wp.request(f"devices/{review['id']}", session=reader, method="DELETE", status=204)
        visible("This display was disconnected. Pair again to continue.")
        key("KEYCODE_BACK")
        print("Android TV paired, reconnected and used D-pad to play, pause, confirm reading and hand back the exact word.")
    finally:
        android("reverse", "--remove", port)


if __name__ == "__main__":
    fixture.display_probe = check
    fixture.run(True, False, False, False)
