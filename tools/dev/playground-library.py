"""Run a private, loopback-only Playground server with a separate database and TV pairing.

Requires a local .env with KAVITA_API_KEY and either WORDPERCH_DEV_KAVITA or the
existing development stack's Kavita origin. No keys are passed to Gradle or the UI.
Run with Python 3, JDK 17 and a built :services:server:installPlayground.
"""
from contextlib import closing, suppress
from tempfile import TemporaryDirectory
import sqlite3
import shutil
import fcntl
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys
import time
from urllib.parse import urlencode

os.umask(0o077)
os.environ["WORDPERCH_DEV_STATE"] = ".dev-stack-playground"
os.environ["WORDPERCH_DEV_PORT"] = "18792"
sys.path.insert(0, str(Path(__file__).resolve().parent))
from stack import PORT, ROOT, STATE, fixture, server_env

sessions = STATE / "sessions.json"


def main():
    origin = os.environ.get("WORDPERCH_DEV_KAVITA")
    if not origin:
        config = ROOT / ".dev-stack/stack.json"
        if not config.is_file():
            sys.exit("Set WORDPERCH_DEV_KAVITA to the local Kavita origin first.")
        origin = json.loads(config.read_text())["kavita"]
    if not (ROOT / ".env").is_file():
        sys.exit("A local .env with KAVITA_API_KEY is required.")
    key = next((line.partition("=")[2].strip().strip("\"'") for line in
               (ROOT / ".env").read_text().splitlines() if line.startswith("KAVITA_API_KEY=")), "")
    if not key:
        sys.exit("KAVITA_API_KEY is missing in the local .env.")
    executable = ROOT / "services/server/build/playground/wordperch/bin/wordperch"
    if not executable.is_file():
        sys.exit("First run tools/dev/gradlew :services:server:installPlayground")
    STATE.mkdir(mode=0o700, exist_ok=True)
    STATE.chmod(0o700)
    # Two windows can start before either has published its sessions. Keep ownership
    # through server shutdown so only the process that paired the TV can clean up.
    with (STATE / "launcher.lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print("Attaching to the existing Playground library.", flush=True)
            return
        # Keep the JVM's class path stable while installPlayground builds the next revision.
        with TemporaryDirectory(dir=STATE, prefix="run-") as tmp:
            runtime = Path(tmp)
            plugins = runtime / "plugins"
            plugins.mkdir()
            home = shutil.copytree(executable.parents[1], runtime / "server")
            run_library(origin, key, home / "bin" / executable.name, preview_environment(plugins))


def preview_environment(plugins):
    # Never pass through arbitrary provider settings, Java options, credentials,
    # plugin directories, a host home directory or a public origin.
    names = {"PATH", "JAVA_HOME", "LANG", "LC_ALL"} | {
        "WORDPERCH_" + suffix for suffix in (
            "STATE_DIR", "ASSETS_DIR", "KEY_FILE", "KAVITA_URL", "ALLOW_PRIVATE_HTTP",
            "ALLOW_READER_ADMISSION", "BASE_PATH", "WEB_DIR", "BIND_ADDRESS", "PORT",
            "LOCAL_PORT", "PUBLIC_ORIGIN",
        )
    }
    env = {name: value for name, value in server_env().items() if name in names}
    env.update(HOME=str(STATE), WORDPERCH_PLUGINS_DIR=str(plugins))
    # The WP-06 local model is optional. The provider verifies this exact digest on loopback
    # before sending a request. No cloud provider, download or user-supplied origin is involved.
    if os.environ.get("WORDPERCH_PREVIEW_ASK", "local") == "local":
        env.update(WORDPERCH_LOCAL_OLLAMA_ORIGIN="http://127.0.0.1:11434",
                   WORDPERCH_LOCAL_OLLAMA_MODEL="qwen2.5:3b",
                   WORDPERCH_LOCAL_OLLAMA_DIGEST="357c53fb659c5076de1d65ccb0b397446227b71a42be9d1603d46168015c9e4b")

    return env


def preview_grant(profile, env):
    """Only the reader who signed in to the isolated local preview gets a model grant."""
    model = env.get("WORDPERCH_LOCAL_OLLAMA_MODEL")
    if not model:
        return
    database = STATE / "state" / "wordperch.sqlite3"
    if database.resolve(strict=True) != ROOT / ".dev-stack-playground/state/wordperch.sqlite3":
        raise RuntimeError("Refusing to grant outside the isolated Playground.")
    pin = model + "@" + env["WORDPERCH_LOCAL_OLLAMA_DIGEST"]
    with closing(sqlite3.connect(database.as_uri() + "?mode=rw", uri=True)) as db, db:
        db.execute("""INSERT OR IGNORE INTO local_provider_grant(principal_id,profile,granted_at,can_schedule)
                      SELECT r.id,?,?,0 FROM library_reader r JOIN library_active_source a
                      ON a.connection_id=r.connection_id WHERE r.active=1 AND r.id=?""",
                   (pin, int(time.time()), profile["id"]))


def run_library(origin, key, executable, env):
    with socket.socket() as check:
        # A just-closed preview can still have connections in TIME_WAIT.
        check.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        check.bind(("127.0.0.1", PORT))
        check.listen()
    sessions.unlink(missing_ok=True)
    def admin(command):
        return subprocess.check_output([str(executable), "admin", command], env=env, text=True, stderr=subprocess.PIPE).strip()

    if not (STATE / "key.tink").exists():
        admin("init-key")
    first = not (STATE / "origin").exists()
    if not first and (STATE / "origin").read_text() != origin:
        sys.exit("The Playground is already connected to a different library.")
    if first:
        try:
            code = admin("claim")
        except subprocess.CalledProcessError as error:
            # If the initial Kavita setup was interrupted after claiming the isolated database.
            if "An owner already exists" not in error.stderr:
                raise
            code = admin("recover")
    wp = fixture.WordPerch(PORT)
    wp.origin = f"http://127.0.0.1:{PORT}"

    def stop(*_):
        raise SystemExit

    signal.signal(signal.SIGTERM, stop)
    reader = tv = None
    with (STATE / "server.log").open("a") as log:
        server = subprocess.Popen([str(executable)], env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    sys.exit("Playground server exited. See its local log.")
                try:
                    wp.request("setup/status")
                    break
                except OSError:
                    time.sleep(0.25)
            else:
                sys.exit("Playground server startup timed out.")
            if first:
                _, owner = wp.request("setup/claim", body={"code": code, "name": "Playground"}, status=201)
                wp.request("admin/library", body={"origin": origin, "authKey": key}, session=owner)
                (STATE / "origin").write_text(origin)
            profile, reader = wp.request("auth/kavita", body={"key": key})
            preview_grant(profile, env)
            pair, _ = wp.request("pairings", body={"name": "Playground TV", "apiMajor": 2}, status=201)
            route = "pairings/" + pair["id"]
            wp.request(route + "/approve", body={"code": pair["code"]}, session=reader, status=204)
            _, tv = wp.request(route + "/exchange", body={"proof": pair["proof"]})
            # Only the catalog launcher reads these. Never export them to an app or a fixture.
            tmp = sessions.with_suffix(".tmp")
            title = os.environ.get("WORDPERCH_PREVIEW_TITLE")
            book = None
            if title:
                found, _ = wp.request("search?" + urlencode({"query": title}), session=reader)
                book = found.get("top")
            for _ in range(90):
                if book:
                    break
                book = wp.request("home", session=reader, timeout=60)[0].get("featured")
                if not book:
                    time.sleep(2)
            if not book:
                sys.exit("The preview account has no readable books yet. Check catalog sync and permissions.")
            tmp.write_text(json.dumps({"reader": reader, "tv": tv, "book": str(book["id"])}))
            tmp.replace(sessions)
            print("Playground library ready on loopback.", flush=True)
            server.wait()
        finally:
            sessions.unlink(missing_ok=True)
            if server.poll() is None:
                if tv:
                    with suppress(OSError, AssertionError):
                        wp.request("display", session=tv, method="DELETE", status=(200, 204), timeout=3)
                if reader:
                    with suppress(OSError, AssertionError):
                        wp.request("auth/logout", session=reader, method="POST", status=(200, 204), timeout=3)
                server.terminate()
                try:
                    server.wait(15)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait()


if __name__ == "__main__":
    main()
