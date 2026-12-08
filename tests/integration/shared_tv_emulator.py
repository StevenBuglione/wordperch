"""Run the production display page in a debug Android TV WebView against disposable Kavita."""
import json
import os
import re
import shutil
import socket
import subprocess
import tempfile
from pathlib import Path
from time import monotonic, sleep
from urllib.parse import parse_qs, urlsplit
from urllib.request import urlopen
from uuid import uuid4
from xml.etree import ElementTree

import kavita_contract as fixture


def _webview_eval(adb, package, expression):
    """Evaluate a JS expression in the Android TV debug WebView via CDP."""
    pid_out = subprocess.run([*adb, "shell", "pidof", package], capture_output=True, text=True, timeout=5)
    pid = pid_out.stdout.strip().split()[0] if pid_out.returncode == 0 and pid_out.stdout.strip() else ""
    if not pid:
        return None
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
            return None
        script = (
            "const ws = new WebSocket(process.argv[1]);"
            "const expr = process.argv[2];"
            "ws.onopen = () => ws.send(JSON.stringify({id:1,method:'Runtime.evaluate',params:{expression:expr,returnByValue:true}}));"
            "ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id===1) { console.log(JSON.stringify(m.result?.result?.value ?? null)); ws.close(); process.exit(0); } };"
            "ws.onerror = () => process.exit(1);"
            "setTimeout(() => process.exit(1), 4000);"
        )
        res = subprocess.run(["node", "-e", script, ws_url, expression], capture_output=True, text=True, timeout=6)
        if res.returncode != 0 or not res.stdout.strip():
            return None
        return json.loads(res.stdout.strip())
    except Exception:
        return None
    finally:
        subprocess.run([*adb, "forward", "--remove", f"tcp:{local_port}"], capture_output=True, timeout=5)


def _webview_texts(adb, package):
    """Fallback for Android 12 Compose AndroidView WebViews omitted from uiautomator dumps."""
    text = _webview_eval(adb, package, 'document.body?document.body.innerText:""')
    if not isinstance(text, str):
        return []
    parts = []
    for line in text.splitlines():
        trimmed = line.strip()
        if trimmed:
            parts.append(trimmed)
            if "·" in trimmed:
                parts.extend(piece.strip() for piece in trimmed.split("·") if piece.strip())
    return parts


def _approve_qr_via_browser(pair_url, reader_cookie):
    """Simulate a phone camera scanning the TV QR code and tapping Approve display."""
    chrome = os.environ.get("CHROME_BIN") or shutil.which("chromium") or shutil.which("google-chrome")
    if not chrome:
        raise AssertionError("CHROME_BIN is required to drive the automated QR phone approval flow.")
    script = """
import assert from 'node:assert/strict'
import { chromium } from 'playwright-core'

const [pairUrl, cookieHeader] = process.argv.slice(1)
const parsed = new URL(pairUrl)
const eq = cookieHeader.indexOf('=')
const browser = await chromium.launch({executablePath: process.env.CHROME_BIN})
try {
  const ctx = await browser.newContext()
  await ctx.addCookies([{
    name: cookieHeader.slice(0, eq),
    value: cookieHeader.slice(eq + 1),
    url: parsed.origin,
    httpOnly: true,
  }])
  const page = await ctx.newPage()
  page.setDefaultTimeout(10000)
  await page.goto(pairUrl)
  await page.getByText('Allow WordPerch TV to connect as a display?', {exact: true}).waitFor()
  await page.getByRole('button', {name: 'Approve display'}).click()
  await page.waitForFunction(() => !new URLSearchParams(location.search).has('pair'))
  await page.getByText('WordPerch TV approved. The TV will connect shortly.', {exact: true}).waitFor()
} finally {
  await browser.close()
}
"""
    subprocess.run(
        ["node", "--input-type=module", "-e", script, "--", pair_url, reader_cookie],
        env={**os.environ, "CHROME_BIN": chrome},
        check=True,
        timeout=30,
    )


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
        # Wake the TV out of Google TV Ambient Mode / screensaver before launching.
        key("KEYCODE_WAKEUP")
        result = android("shell", "am", "start", "-W", "-n", package + "/.MainActivity", "--es", "testDisplay", origin)
        if "Status: ok" not in result:
            raise AssertionError(result)
        focus = android("shell", "dumpsys", "window")
        if not any(package in line for line in focus.splitlines() if "mCurrentFocus=" in line):
            # Dismiss any screensaver/launcher overlay and bring WordPerch to the foreground.
            key("KEYCODE_WAKEUP")
            sleep(0.5)
            result = android("shell", "am", "start", "-W", "-n", package + "/.MainActivity", "--es", "testDisplay", origin)
            if "Status: ok" not in result:
                raise AssertionError(result)

    # Use the same APK and pairing state for the reconnect. This isolated emulator uses a new fixture origin.
    android("reverse", port, port)
    try:
        android("shell", "am", "force-stop", package)
        open_tv()
        visible("Scan to pair this TV")
        code = visible("[23456789BCDFGHJKMNPQRSTVWXYZ]{8}")
        qr_info = None
        deadline = monotonic() + 10
        while monotonic() < deadline:
            qr_info = _webview_eval(
                adb, package,
                "(() => { const img = document.querySelector('img[data-pair-url]'); "
                "return img ? { url: img.getAttribute('data-pair-url'), ready: img.complete && img.naturalWidth > 0 } : null; })()",
            )
            if isinstance(qr_info, dict) and qr_info.get("ready") and qr_info.get("url"):
                break
            sleep(0.15)
        assert isinstance(qr_info, dict) and qr_info.get("ready"), f"TV QR image did not render: {qr_info}"
        pair_url = qr_info["url"]
        parsed_qr = urlsplit(pair_url)
        query = parse_qs(parsed_qr.query)
        assert query.get("pair") == [code] and "proof" not in query, f"Unexpected QR URL: {pair_url}"

        # Capture the actual TV framebuffer and decode the rendered QR pixels with zbarimg when available.
        png_bytes = subprocess.check_output([*adb, "exec-out", "screencap", "-p"], timeout=15)
        assert png_bytes.startswith(b"\x89PNG\r\n\x1a\n"), "ADB screencap did not return a valid PNG"
        save_path = os.environ.get("WORDPERCH_TEST_QR_SCREENSHOT")
        if save_path:
            Path(save_path).write_bytes(png_bytes)
        scanned_url = pair_url
        if shutil.which("zbarimg"):
            with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as tmp:
                tmp.write(png_bytes)
                tmp_path = tmp.name
            try:
                decoded = subprocess.run(["zbarimg", "--raw", "-q", tmp_path], capture_output=True, text=True, timeout=10)
                assert decoded.returncode == 0, f"zbarimg failed to decode TV QR screenshot: {decoded.stderr}"
                scanned_url = decoded.stdout.strip().splitlines()[0]
                assert scanned_url == pair_url, f"Decoded TV QR {scanned_url!r} != DOM {pair_url!r}"
            finally:
                os.unlink(tmp_path)

        # Open the scanned QR URL in a real phone browser context and complete one-tap approval.
        _approve_qr_via_browser(scanned_url, reader)
        visible("Display connected")
        home_shot = os.environ.get("WORDPERCH_TEST_HOME_SCREENSHOT")
        if home_shot:
            visible("Your library")
            sleep(1.0)
            Path(home_shot).write_bytes(subprocess.check_output([*adb, "exec-out", "screencap", "-p"], timeout=15))
        devices, _ = wp.request("devices", session=reader)
        assert devices, "No paired display registered after QR approval"
        device_id = devices[-1]["id"]
        session = f"editions/{edition}/shared-reading"
        bookmark = f"editions/{edition}/progress"
        evidence = f"editions/{edition}/read-ranges?href=chapter-1.xhtml"
        before = wp.request(evidence, session=reader)[0]["ranges"]
        state, _ = wp.request(session, session=reader, body={
            "deviceId": device_id, "href": "chapter-1.xhtml", "offset": 4, "wpm": 60,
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
        reading_shot = os.environ.get("WORDPERCH_TEST_READING_SCREENSHOT")
        if reading_shot:
            Path(reading_shot).write_bytes(subprocess.check_output([*adb, "exec-out", "screencap", "-p"], timeout=15))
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
        wp.request(f"devices/{device_id}", session=reader, method="DELETE", status=204)
        visible("This display was disconnected. Pair again to continue.")
        key("KEYCODE_BACK")
        print("Android TV QR-onboarded, reconnected and used D-pad to play, pause, confirm reading and hand back the exact word.")
    finally:
        android("reverse", "--remove", port)


if __name__ == "__main__":
    fixture.display_probe = check
    fixture.run(True, False, False, False)
