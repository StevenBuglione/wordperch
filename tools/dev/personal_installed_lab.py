#!/usr/bin/env python3
"""Workstation only. Exercise the installed WordPerch Personal app across restarts (#46).

    personal_installed_lab.py setup             # new private profile, server, disposable EPUB, installed launcher
    personal_installed_lab.py start [--clock +400d]
    personal_installed_lab.py connect MODEL     # Settings sign-in and preferred model, run while signing in
    personal_installed_lab.py returning MODEL   # after a restart: same account and model, no new sign-in
    personal_installed_lab.py explain           # cancel once, allow once, save twice
    personal_installed_lab.py gone LABEL        # access refused, then the note and citation with no inference
    personal_installed_lab.py revoke | lock | unlock | stop | teardown

The profile is ~/.local/state/wordperch/lab/personal-desktop, a 0700 folder outside the repository.
It holds a private D-Bus and GNOME Keyring, so the desktop keyring is never read or changed, and
the sign-in survives restarts like the reader's own Secret Service. The installed desktop entry is
started by the compositor without a terminal. Its system-browser calls go to a router in the
profile: the reader tab is driven by Playwright, and the provider's sign-in page is left in a file
for the operator to open in their own browser. Nothing here prints launch tickets, callback
addresses, cookies or tokens, or reads the keyring's files. No automatic retry and no API fallback.
Package first: WORDPERCH_PERSONAL_PORT=18846 tools/dev/package-personal-desktop --explain, then build
:services:server:distZip. Run with the reader-preview Python (Playwright), Chromium and hyprctl.
"""
import json
import os
from pathlib import Path
import secrets
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import time
from contextlib import closing, contextmanager
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/integration"))
QUOTE = "Elin handed the blue atlas to Rowan before the ferry sailed."
PARAGRAPHS = ("Earlier, a note was left on the dock.", QUOTE, "No later chapter may be sent with the passage.")
UNITS = ("wordperch-lab-server", "wordperch-lab-kavita", "wordperch-lab-vault", "wordperch-lab-bus")
WINDOW = "WordPerch Personal"


def report(message):
    print(message, flush=True)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def profile(create=False):
    path = lab_state.profile("personal-desktop", require)
    if create:
        require(not path.exists() and not path.is_symlink(), "The lab profile exists. Run teardown --delete first.")
        path.parents[2].mkdir(parents=True, exist_ok=True)
        for folder in (path.parent.parent, path.parent, path):
            folder.mkdir(mode=0o700, exist_ok=True)
    require(not any(p.is_symlink() for p in (path, path.parent, path.parent.parent)), "Profile must not be a symlink")
    info = path.lstat()
    require(path.is_dir() and info.st_uid == os.getuid() and info.st_mode & 0o777 == 0o700,
            "The lab profile must be a 0700 directory owned by you")
    require(not path.resolve().is_relative_to(ROOT.resolve()), "The lab profile must be outside the repository")
    return path


def config(home):
    return json.loads((home / "config.json").read_text())


def record(home, phase, **facts):
    entry = dict(time=time.strftime("%Y-%m-%dT%H:%M:%S%z"), phase=phase, **facts)
    with open(home / "results.jsonl", "a") as log:
        log.write(json.dumps(entry) + "\n")
    report(phase + " " + json.dumps(facts))


def systemd_run(unit, command, env):
    subprocess.run(["systemctl", "--user", "reset-failed", unit], stderr=subprocess.DEVNULL)
    args = ["systemd-run", "--user", "--quiet", "--collect", "--unit", unit, "-p", "UMask=0077"]
    args += [f"--setenv={k}={v}" for k, v in env.items()]
    subprocess.run(args + ["--", *command], check=True)


def active(unit):
    return subprocess.run(["systemctl", "--user", "is-active", "--quiet", unit]).returncode == 0


def stop_unit(unit):
    if active(unit):
        subprocess.run(["systemctl", "--user", "stop", unit], check=True)


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def server_env(home, cfg):
    srv = home / "server"
    return {"HOME": str(srv / "home"), "PATH": "/run/current-system/sw/bin", "LANG": "C.UTF-8",
            "JAVA_HOME": cfg["java_home"], "WORDPERCH_STATE_DIR": str(srv / "db"),
            "WORDPERCH_ASSETS_DIR": str(srv / "assets"), "WORDPERCH_PLUGINS_DIR": str(srv / "plugins"),
            "WORDPERCH_WEB_DIR": str(ROOT / "apps/web-kmp/build/dist/wasmJs/productionExecutable"),
            "WORDPERCH_KEY_FILE": str(srv / "key"), "WORDPERCH_BIND_ADDRESS": "127.0.0.1",
            "WORDPERCH_PORT": str(cfg["port"]), "WORDPERCH_LOCAL_PORT": str(cfg["port"]),
            "WORDPERCH_ALLOW_READER_ADMISSION": "true", "WORDPERCH_ALLOW_PRIVATE_HTTP": "true",
            "WORDPERCH_KAVITA_URL": f"http://127.0.0.1:{cfg['kavita']}", "WORDPERCH_PERSONAL_PASSAGES": "1"}


def wordperch(cfg):
    from kavita_contract import WordPerch
    wp = WordPerch(cfg["port"])
    wp.origin = f"http://127.0.0.1:{cfg['port']}"
    return wp


def wait_for_server(cfg):
    wp = wordperch(cfg)
    for _ in range(150):
        try:
            wp.request("setup/status")
            return wp
        except OSError:
            time.sleep(.2)
    raise RuntimeError("Server did not start")


def start_support(home, cfg):
    bus = f"unix:path={home}/run/bus"
    if not active("wordperch-lab-bus"):
        systemd_run("wordperch-lab-bus", [cfg["dbus"], "--session", "--address=" + bus, "--nofork", "--nopidfile"], {})
        time.sleep(.5)
    if not active("wordperch-lab-vault"):
        unlock(home, cfg)
    if not active("wordperch-lab-kavita"):
        systemd_run("wordperch-lab-kavita", [sys.executable, "-I", __file__, "kavita"],
                    {"XDG_STATE_HOME": os.environ.get("XDG_STATE_HOME") or str(Path.home() / ".local/state")})


def unlock(home, cfg):
    """(Re)start the lab keyring. --unlock reads the generated test password on standard input."""
    stop_unit("wordperch-lab-vault")
    systemd_run("wordperch-lab-vault", ["/bin/sh", "-c", 'exec "$0" --unlock --foreground --components=secrets < "$1"',
                                        cfg["keyring"], str(home / "vault.pass")],
                {"DBUS_SESSION_BUS_ADDRESS": f"unix:path={home}/run/bus", "XDG_DATA_HOME": str(home / "vault"),
                 "XDG_RUNTIME_DIR": str(home / "run"), "HOME": str(home / "vault")})
    time.sleep(1)
    require(active("wordperch-lab-vault"), "Lab keyring did not start")


def lock(home):
    out = subprocess.run(["busctl", f"--address=unix:path={home}/run/bus", "call", "org.freedesktop.secrets",
                          "/org/freedesktop/secrets", "org.freedesktop.Secret.Service", "Lock", "ao", "1",
                          "/org/freedesktop/secrets/collection/login"], check=True, capture_output=True, text=True)
    require('"/org/freedesktop/secrets/collection/login"' in out.stdout, "Keyring did not lock")
    state = subprocess.run(["busctl", f"--address=unix:path={home}/run/bus", "get-property", "org.freedesktop.secrets",
                            "/org/freedesktop/secrets/collection/login", "org.freedesktop.Secret.Collection", "Locked"],
                           check=True, capture_output=True, text=True).stdout.strip()
    require(state == "b true", "Keyring still unlocked")


def nix_link(home, name, attr):
    link = home / "tools" / name
    subprocess.run(["nix", "build", "--out-link", str(link), "nixpkgs#" + attr], check=True)
    return link.resolve()


def write_router(home, port):
    """The lab's system browser. Keep the one-use reader offer and the provider page in private files."""
    router = home / "router"
    router.write_text(f"""#!/bin/sh
umask 077
case "$1" in
    http://127.0.0.1:{port}/reader/*) target=launch ;;
    https://auth.openai.com/*) target=auth ;;
    *) exit 1 ;;
esac
printf '%s\\n' "$1" > "{home}/run/$target.part" && mv "{home}/run/$target.part" "{home}/run/$target"
""")
    router.chmod(0o700)
    return router


def setup():
    from intelligence_demo import synthetic_reading
    home = profile(create=True)
    os.umask(0o077)
    for sub in ("run", "vault", "shots", "server/home", "server/db", "xdg/data/applications", "xdg/config", "tools"):
        (home / sub).mkdir(parents=True, exist_ok=True)
    launcher = ROOT / "apps/personal/build/preview/wordperch-personal"
    entry = launcher.with_suffix(".desktop")
    require(entry.is_file(), "Package the personal app first")
    port = int(launcher.read_text().split()[-1])
    java = next(p for p in launcher.read_text().split() if p.endswith("/bin/java"))
    cfg = dict(port=port, kavita=free_port(), java_home=str(Path(java).parents[1]),
               dbus=str(nix_link(home, "dbus", "dbus") / "bin/dbus-daemon"),
               keyring=str(nix_link(home, "keyring", "gnome-keyring") / "bin/gnome-keyring-daemon"),
               faketime=str(nix_link(home, "faketime", "libfaketime") / "lib/libfaketime.so.1"))
    require(not subprocess.run(["ss", "-ltnH", f"sport = :{port}"], capture_output=True, text=True).stdout.strip(),
            f"Port {port} is in use. Package with another WORDPERCH_PERSONAL_PORT.")
    (home / "vault.pass").write_text(secrets.token_urlsafe(24))
    (home / "config.json").write_text(json.dumps(cfg))
    archive = max((ROOT / "services/server/build/distributions").glob("wordperch*.zip"), key=lambda p: p.stat().st_mtime)
    with ZipFile(archive) as zipped:
        zipped.extractall(home / "server/dist")
    server = next((home / "server/dist").glob("*/bin/wordperch"))
    server.chmod(0o700)
    cfg["server"] = str(server)
    (home / "config.json").write_text(json.dumps(cfg))
    # Install the packaged entry as is. Its Exec line is the launcher the builder produced.
    shutil.copy(entry, home / "xdg/data/applications/wordperch-personal.desktop")
    router = write_router(home, port)
    (home / "xdg/data/applications/wordperch-lab-browser.desktop").write_text(
        f"[Desktop Entry]\nType=Application\nName=WordPerch lab browser\nExec={router} %u\nNoDisplay=true\n")
    (home / "xdg/config/mimeapps.list").write_text(
        "[Default Applications]\nx-scheme-handler/http=wordperch-lab-browser.desktop\n"
        "x-scheme-handler/https=wordperch-lab-browser.desktop\n")
    start_support(home, cfg)
    env = server_env(home, cfg)
    admin = lambda action: subprocess.check_output([cfg["server"], "admin", action], env=env,
                                                   stderr=subprocess.DEVNULL, text=True).strip()
    admin("init-key")
    owner = admin("claim")
    systemd_run("wordperch-lab-server", [cfg["server"]], env)
    wp = wait_for_server(cfg)
    wp.request("setup/claim", body=dict(code=owner, name="Personal"), status=201)
    _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    (home / "reader.cookie").write_text(reader)
    book = synthetic_reading(home / "server/db", open_book=lambda b: wp.request(
        f"books/{b}/prepare", method="POST", session=reader)[0], in_context=True, text=QUOTE,
        note_text="Who received the atlas?\n\nRowan.\n\n#flashcard")
    require(wp.request("me/intelligence?book=" + book, session=reader)[0]["personalPassages"], "Personal Explain is off")
    cfg["book"] = book
    (home / "config.json").write_text(json.dumps(cfg))
    stop_unit("wordperch-lab-server")
    record(home, "setup", port=port, packaged=str(entry.relative_to(ROOT)), notes=1)


def kavita():
    from http.server import ThreadingHTTPServer
    from intelligence_demo import Books, sample_publication
    cfg = config(profile())
    with ThreadingHTTPServer(("127.0.0.1", cfg["kavita"]), Books) as books:
        books.epub = sample_publication(PARAGRAPHS)
        books.serve_forever()


def app_pids():
    pids = []
    for proc in Path("/proc").iterdir():
        if proc.name.isdigit():
            try:
                cmd = (proc / "cmdline").read_bytes().split(b"\0")
            except OSError:
                continue
            if b"wordperch.personal.MainKt" in cmd and any(str(ROOT).encode() in part for part in cmd):
                pids.append(int(proc.name))
    return pids


def start(clock=None):
    home = profile()
    cfg = config(home)
    require(not app_pids(), "WordPerch Personal is already running")
    start_support(home, cfg)
    if not active("wordperch-lab-server"):
        systemd_run("wordperch-lab-server", [cfg["server"]], server_env(home, cfg))
    wait_for_server(cfg)
    for stale in ("launch", "auth"):
        (home / "run" / stale).unlink(missing_ok=True)
    env = {"XDG_DATA_HOME": home / "xdg/data", "XDG_CONFIG_HOME": home / "xdg/config",
           "DBUS_SESSION_BUS_ADDRESS": f"unix:path={home}/run/bus"}
    if clock:
        # Only the personal app's wall clock moves. Monotonic timers stay real.
        env.update(LD_PRELOAD=cfg["faketime"], FAKETIME=clock, FAKETIME_DONT_FAKE_MONOTONIC="1")
    # The compositor starts the installed entry, as a launcher click would. No terminal is attached.
    command = "env " + " ".join(f"{k}={v}" for k, v in env.items()) + " gtk-launch wordperch-personal"
    if os.environ.get("WORDPERCH_LAB_DIAGNOSE") == "1":
        # Diagnosis only: the launcher itself, with its output kept in the private profile.
        launcher = ROOT / "apps/personal/build/preview/wordperch-personal"
        command = command.replace("gtk-launch wordperch-personal", f"{launcher} > {home}/app.log 2>&1")
    require("]]" not in command, "Unexpected launch command")
    hypr("hl.dsp.exec_cmd([[" + command + "]])")
    for _ in range(150):
        if (home / "run/launch").exists() and app_pids():
            record(home, "start", app=len(app_pids()), server=active("wordperch-lab-server"), clock=clock or "real")
            return
        time.sleep(.2)
    raise RuntimeError("The installed app did not open the reader")


def stop():
    home = profile()
    for pid in app_pids():
        os.kill(pid, signal.SIGTERM)
    for _ in range(100):
        if not app_pids():
            break
        time.sleep(.1)
    require(not app_pids(), "WordPerch Personal did not quit")
    stop_unit("wordperch-lab-server")
    record(home, "stop", app=0, server=active("wordperch-lab-server"))


def windows():
    clients = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"]))
    mine = set(app_pids())
    return [c for c in clients if c["title"] == WINDOW and c["pid"] in mine]


def capture(home, window, name):
    x, y = window["at"]
    w, h = window["size"]
    subprocess.run(["grim", "-g", f"{x},{y} {w}x{h}", str(home / "shots" / (name + ".png"))], check=True)


def hypr(expression):
    out = subprocess.run(["hyprctl", "dispatch", expression], capture_output=True, text=True)
    require(out.returncode == 0 and out.stdout.strip() == "ok", "Compositor refused a dispatch")


def press(window, *keys):
    # Keys go to the review window by address, never to whichever window has focus.
    for key in keys:
        for state in ("down", "up"):
            hypr(f'hl.dsp.send_key_state({{ mods = "", key = "{key}", state = "{state}", '
                 f'window = "address:{window["address"]}" }})')
            time.sleep(.05)
        time.sleep(.3)


@contextmanager
def reader_tab(home):
    from playwright.sync_api import sync_playwright
    cfg = config(home)
    wp = wordperch(cfg)
    target = home / "run/launch"
    for _ in range(100):
        if target.exists():
            break
        time.sleep(.2)
    launch = target.read_text().strip()
    target.unlink()
    settings = wp.origin + "/reader/#/settings/intelligence"
    require(launch.startswith(settings + "?personal=") and launch.endswith(".reader"), "Unexpected launch")
    bridge = "http://127.0.0.1:" + str(int(launch.split("?personal=")[1].split(".")[0]))
    reader = (home / "reader.cookie").read_text()
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=shutil.which("chromium"),
                                       args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        context = browser.new_context(service_workers="block", viewport=dict(width=1440, height=900))
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(
            (wp.origin + "/", bridge + "/")) else r.abort())
        name, value = reader.split("=", 1)
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        page.set_default_timeout(15000)
        errors, actions = [], []
        page.on("pageerror", lambda e: errors.append(e.name))
        page.on("request", lambda r: actions.append(r.post_data_json["action"])
                if r.method == "POST" and r.url == bridge + "/account" else None)
        steps = []

        def observe(r):
            if r.request.method != "POST":
                return
            if r.url == bridge + "/passage":
                steps.append(("passage", r.request.post_data_json.get("step"), r.status))
            elif "/intelligence/" in r.url:
                steps.append((r.url.split("?")[0].split("/")[-1], r.status))
        page.on("response", observe)
        with page.expect_response(bridge + "/attach") as attached:
            page.goto(launch)
        require(attached.value.ok, "Bridge refused the tab")
        tab = dict(page=page, wp=wp, reader=reader, bridge=bridge, settings=settings, cfg=cfg, errors=errors, actions=actions)
        try:
            yield tab
        except Exception:
            page.screenshot(path=str(home / "shots/error.png"))
            report("Steps " + json.dumps(steps[-12:]))
            raise
        finally:
            browser.close()


def shot(home, page, name):
    page.wait_for_timeout(500)
    page.screenshot(path=str(home / "shots" / (name + ".png")))


def click(page, label, exact=False):
    control = page.get_by_role("button", name=label, exact=exact).first
    control.wait_for()
    page.wait_for_timeout(350)
    control.click(force=True)


def account(tab, label, action, timeout=20000):
    page = tab["page"]
    with page.expect_response(lambda r: r.url == tab["bridge"] + "/account" and r.request.method == "POST" and
                              r.request.post_data_json["action"] == action and
                              r.request.post_data_json.get("slot", 0) == 0, timeout=timeout) as result:
        click(page, label)
    require(result.value.ok, "Account bridge refused " + action)
    return result.value.json()


def open_chatgpt(tab):
    return account(tab, "ChatGPT ChatGPT plan", "STATUS")


def choose_model(tab, model):
    rows = account(tab, "Preferred model", "LIST_MODELS")["models"]["rows"]
    titles = [row["title"] for row in rows]
    require(model in titles, f"{model} is not visible ({len(titles)} models)")
    saved = account(tab, model, "PREFER_MODEL")
    require(saved["preferredModel"] == model, "Preference not saved")
    return len(titles)


def connect(model):
    home = profile()
    with reader_tab(home) as tab:
        status = open_chatgpt(tab)
        require(status["state"] == "SIGNED_OUT", "The clean profile already has an account")
        report("Finish sign-in with the provider page saved in the lab profile's run/auth file.")
        signed = account(tab, "Continue with ChatGPT", "CONNECT", timeout=600000)
        require(signed["state"] == "PLAN", "Plan permission not granted: " + signed["state"])
        if signed.get("notice") == "FIRST_PLAN":
            tab["page"].wait_for_timeout(600)
            tab["page"].keyboard.press("Escape")
        tab["page"].wait_for_timeout(500)
        count = choose_model(tab, model)
        shot(home, tab["page"], "connected")
        record(home, "connect", state=signed["state"], notice=signed.get("notice", "NONE"), visible_models=count,
               model=model, errors=len(tab["errors"]))


def returning(model):
    home = profile()
    with reader_tab(home) as tab:
        status = open_chatgpt(tab)
        shot(home, tab["page"], "returning")
        require(status["state"] == "PLAN" and status.get("preferredModel") == model, "Not the returning account")
        record(home, "returning", state=status["state"], model=status.get("preferredModel"),
               actions=sorted(set(tab["actions"])), errors=len(tab["errors"]))
        require("CONNECT" not in tab["actions"], "The returning app asked for a new sign-in")


def notes(tab):
    page = tab["page"]
    page.goto(tab["wp"].origin + "/reader/#/notebook")
    control = page.get_by_role("tab", name="Explain", exact=True)
    control.wait_for()
    page.wait_for_timeout(400)
    with page.expect_response("**/books/*/intelligence/run") as result:
        control.click(force=True)
    require(result.value.ok, "Explain choices failed")
    page.wait_for_timeout(2500)


def usage(tab):
    return tab["wp"].request("me/intelligence/usage", session=tab["reader"])[0]


def decide(home, name, allow):
    for _ in range(150):
        found = windows()
        if found:
            break
        time.sleep(.2)
    require(found, "The review window did not open")
    window = found[0]
    time.sleep(1.2)
    capture(home, window, name)
    if allow:
        # The operator checks the capture first and writes "allow" to run/decision.
        decision = home / "run/decision"
        decision.unlink(missing_ok=True)
        report("Review captured. Waiting for the operator's decision.")
        for _ in range(300):
            if decision.exists():
                break
            time.sleep(.2)
        require(decision.exists() and decision.read_text().strip() == "allow", "Operator did not allow")
        decision.unlink()
        press(window, "Tab", "Return")
    else:
        press(window, "Return")
    for _ in range(50):
        if not windows():
            return
        time.sleep(.2)
    raise RuntimeError("The review window stayed open")


def review(home, tab, allow):
    page = tab["page"]
    with page.expect_response("**/books/*/intelligence/run", timeout=150000) as result:
        with page.expect_response("**/books/*/intelligence/prepare") as preview:
            click(page, "Explain with ChatGPT")
        require(preview.value.ok, "Prepare failed")
        plan = preview.value.json()
        require(plan["billing"] == "chatgpt-plan" and [s["quote"] for s in plan["preview"]["sources"]] == [QUOTE],
                "Unexpected plan")
        decide(home, "allow-window" if allow else "cancel-window", allow)
    require(result.value.ok, "Run failed")
    return plan


def explain():
    home = profile()
    with reader_tab(home) as tab:
        page, wp, reader, book = tab["page"], tab["wp"], tab["reader"], tab["cfg"]["book"]
        notes(tab)
        shot(home, page, "highlight")
        plan = review(home, tab, False)
        page.get_by_role("heading", name="Request declined").wait_for()
        require(usage(tab) == [], "A declined request left a receipt")
        record(home, "cancel", model=plan["model"], billing=plan["billing"], receipts=0)
        click(page, "Done")
        plan = review(home, tab, True)
        page.get_by_role("heading", name="Your explanation", exact=True).wait_for(timeout=120000)
        page.get_by_text("Supporting passage", exact=False).first.wait_for()
        shot(home, page, "explanation")
        with page.expect_response("**/books/*/intelligence/save") as saved:
            click(page, "Save to Notes")
        require(saved.value.ok, "Save failed")
        body = saved.value.request.post_data_json
        note = saved.value.json()["noteId"]
        require(body["operationId"] == plan["operationId"], "Saved another operation")
        again = wp.request("books/" + book + "/intelligence/save", body=body, session=reader)[0]
        entries = wp.request("notebook", session=reader)[0]["notes"]
        kept = next(n for n in entries if n["id"] == note)
        receipts = usage(tab)
        require(again["noteId"] == note and len(entries) == 2, "Second save created another note")
        require(kept["quote"] == QUOTE and kept["body"].endswith("\n\n#explanation"), "Note lost its citation")
        require(len(receipts) == 1 and receipts[0]["state"] == "completed", "Expected one completed receipt")
        (home / "explanation.txt").write_text(kept["body"])
        shot(home, page, "saved")
        record(home, "allow", model=plan["model"], receipts=len(receipts), receipt=receipts[0]["state"], notes=len(entries),
               cited=kept["quote"] == QUOTE, mentions=all(w in kept["body"].lower() for w in ("rowan", "atlas")),
               errors=len(tab["errors"]))


def revoke():
    home = profile()
    with reader_tab(home) as tab:
        require(open_chatgpt(tab)["state"] == "PLAN", "Nothing to revoke")
        ended = account(tab, "Sign out and revoke", "REVOKE", timeout=60000)
        shot(home, tab["page"], "revoked")
        record(home, "revoke", state=ended["state"], notice=ended.get("notice", "NONE"))
        require(ended.get("notice") == "REVOKED", "Revocation not confirmed")


def gone(label):
    home = profile()
    windows_before = len(windows())
    with reader_tab(home) as tab:
        page = tab["page"]
        before = usage(tab)
        status = open_chatgpt(tab)
        shot(home, page, label + "-account")
        notes(tab)
        offered = page.get_by_role("button", name="Explain with ChatGPT").count()
        setup_offered = page.get_by_role("button", name="Set up ChatGPT").count()
        shot(home, page, label + "-explain")
        require(offered == 0 and not windows() and usage(tab) == before, "Personal access is still offered")
        facts = dict(state=status["state"], notice=status.get("notice", "NONE"), explain_offered=offered,
                     set_up_offered=setup_offered, review_windows=len(windows()) - windows_before)
    facts.update(reopen(home, label))
    record(home, "gone-" + label, **facts)


def reopen(home, label):
    """A fresh tab with no bridge: Home, the saved explanation, its flashcard and the cited passage."""
    from playwright.sync_api import sync_playwright
    cfg = config(home)
    wp = wordperch(cfg)
    original = (home / "reader.cookie").read_text()
    usage_before = wp.request("me/intelligence/usage", session=original)[0]
    _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    entries = wp.request("notebook", session=reader)[0]["notes"]
    [kept] = [n for n in entries if n["body"].endswith("\n\n#explanation")]
    title = kept["body"].removesuffix("\n\n#explanation")
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=shutil.which("chromium"),
                                       args=["--disable-background-networking", "--enable-unsafe-swiftshader"])
        try:
            context = browser.new_context(service_workers="block", viewport=dict(width=1194, height=834))
            name, value = reader.split("=", 1)
            context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
            context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
            page = context.new_page()
            page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
            page.set_default_timeout(15000)
            calls = []

            def inference(request):
                if request.method == "GET" or request.url.endswith("/study") and \
                        request.post_data_json.get("mode") == "progress":
                    return
                if "/intelligence/" in request.url or request.url.endswith(("/study", "/ask")):
                    calls.append(request.url.split("/")[-1])
            page.on("request", inference)
            page.goto(wp.origin + "/reader/#/")
            click(page, "Saved explanation", exact=True)
            page.get_by_role("heading", name=title, exact=True).wait_for()
            page.get_by_text(QUOTE, exact=True).first.wait_for()
            shot(home, page, label + "-note")
            click(page, "Read passage", exact=True)
            page.wait_for_url(wp.origin + "/reader/#/reader/" + cfg["book"])
            page.get_by_text(QUOTE, exact=False).first.wait_for()
            page.wait_for_timeout(1800)
            shot(home, page, label + "-citation")
        finally:
            browser.close()
    unchanged = wp.request("me/intelligence/usage", session=reader)[0] == usage_before and \
        wp.request("notebook", session=reader)[0]["notes"] == entries
    require(not calls and unchanged, "Reopening the note asked for inference or changed the notebook")
    return dict(note_reopened=True, citation_opened=True, inference_calls=len(calls), receipts=len(usage_before))


def teardown(delete):
    home = profile()
    if app_pids():
        stop()
    for unit in UNITS:
        stop_unit(unit)
    if delete:
        shutil.rmtree(home)
    report("Lab stopped" + (" and profile deleted" if delete else ""))


def main(argv):
    require(argv, __doc__)
    command, rest = argv[0], argv[1:]
    actions = {
        "setup": setup, "kavita": kavita, "stop": stop, "explain": explain, "revoke": revoke,
        "lock": lambda: (lock(profile()), record(profile(), "lock", locked=True)),
        "unlock": lambda: (unlock(profile(), config(profile())), record(profile(), "unlock", locked=False)),
        "start": lambda: start(rest[1] if rest[:1] == ["--clock"] else None),
        "connect": lambda: connect(rest[0]), "returning": lambda: returning(rest[0]),
        "gone": lambda: gone(rest[0]), "teardown": lambda: teardown("--delete" in rest),
    }
    require(command in actions, __doc__)
    actions[command]()


if __name__ == "__main__":
    lab_state.start()
    try:
        main(sys.argv[1:])
    except Exception as exc:
        report("Stopped: " + (str(exc) if type(exc) is RuntimeError else type(exc).__name__))
        sys.exit(1)
