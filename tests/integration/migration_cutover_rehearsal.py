"""Operator-rehearsed V1->V2 migration cutover proof against live stock Kavita and live WordPerch 2.0 HTTP/TV APIs."""
import hashlib
import json
import os
import socket
import subprocess
import sys
from pathlib import Path
from secrets import token_urlsafe
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "server"))
sys.path.insert(0, str(ROOT / "tests/integration"))

import kavita_contract as fixture
from nas_backup import snapshot

EXEC = ROOT / "services/server/build/install/wordperch/bin/wordperch"


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def start_wp(state_dir: Path, assets_dir: Path, key_file: Path, port: int):
    env = {
        **os.environ,
        "WORDPERCH_STATE_DIR": str(state_dir),
        "WORDPERCH_ASSETS_DIR": str(assets_dir),
        "WORDPERCH_KEY_FILE": str(key_file),
        "WORDPERCH_WEB_DIR": str(ROOT / "apps/web-kmp/build/dist/wasmJs/productionExecutable"),
        "WORDPERCH_BASE_PATH": "/private",
        "WORDPERCH_BIND_ADDRESS": "127.0.0.1",
        "WORDPERCH_PORT": str(port),
        "WORDPERCH_LOCAL_PORT": str(port),
        "WORDPERCH_PUBLIC_ORIGIN": "",
        "WORDPERCH_ALLOW_PRIVATE_HTTP": "true",
        "WORDPERCH_ALLOW_READER_ADMISSION": "true",
    }
    proc = subprocess.Popen([str(EXEC)], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    wp = fixture.WordPerch(port)
    deadline = monotonic() + 30
    while monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"WordPerch exited early:\n{proc.stdout.read()}")
        try:
            wp.request("setup/status")
            return proc, wp
        except (URLError, ConnectionError, TimeoutError, AssertionError):
            sleep(0.3)
    proc.kill()
    raise RuntimeError("WordPerch did not become ready")


def main():
    assert EXEC.is_file(), f"Run ./gradlew :services:server:installDist first ({EXEC} missing)"
    with TemporaryDirectory(prefix="wp-cutover-rehearsal-") as tmp:
        root = Path(tmp)
        os.chmod(root, 0o755)
        data = root / "fixtures"
        subprocess.run(["python3", str(ROOT / "fixtures/v2/generate.py"), str(data)], check=True)

        # Stage a clean single-edition library containing the exact EPUB fingerprinted in the populated V1 snapshot.
        lib_alice = root / "kavita-libs" / "AliceLibrary" / "Harbor"
        lib_bob = root / "kavita-libs" / "BobLibrary" / "NightCrossing"
        lib_alice.mkdir(parents=True)
        lib_bob.mkdir(parents=True)
        harbor_src = data / "library/Shared/Harbor/Harbor.epub"
        bob_src = data / "library/Bob Private/Night Crossing/Night Crossing.epub"
        (lib_alice / "Harbor.epub").write_bytes(harbor_src.read_bytes())
        (lib_bob / "Night Crossing.epub").write_bytes(bob_src.read_bytes())

        # Start disposable stock Kavita 0.9.1.4.
        kavita_port = free_port()
        kavita_name = f"wp-cutover-kavita-{kavita_port}"
        subprocess.run(
            [
                "docker", "run", "-d", "--name", kavita_name,
                "-p", f"127.0.0.1:{kavita_port}:5000",
                "-v", f"{root / 'kavita-libs'}:/books:ro",
                "--tmpfs", "/kavita/config:rw",
                "-e", "TZ=UTC",
                fixture.IMAGE,
            ],
            check=True, stdout=subprocess.DEVNULL,
        )
        proc = None
        proc2 = None
        try:
            kavita = fixture.Kavita(kavita_port, "")
            deadline = monotonic() + 90
            while monotonic() < deadline:
                try:
                    kavita.call("Account", status=401)
                    break
                except (URLError, ConnectionError, TimeoutError):
                    sleep(0.5)
            else:
                raise RuntimeError("Kavita timed out")

            admin_pw = "Wp!Cutover-9-" + token_urlsafe(24)
            admin = kavita.call("Account/register", body={"username": "owner", "email": "owner@wordperch.test", "password": admin_pw})["token"]
            owner_key = kavita.call("Account/create-auth-key", body={"name": "owner-key", "keyLength": 32}, auth=admin)["key"]

            # Create Alice & Bob libraries sequentially (stock Kavita defers overlapping scans) and accounts with disjoint ACLs.
            alice_lib = fixture.library(kavita, admin, "AliceLibrary")
            fixture.wait_for_catalog(kavita, admin, [alice_lib])
            while kavita.call("Server/is-task-running", auth=admin, query={"methodName": "ScanLibrary"}):
                sleep(0.25)
            sleep(0.65)
            bob_lib = fixture.library(kavita, admin, "BobLibrary")
            fixture.wait_for_catalog(kavita, admin, [alice_lib, bob_lib])
            _, alice_key, _ = fixture.create_reader(kavita, admin, "alice", [alice_lib], True)
            _, bob_key, _ = fixture.create_reader(kavita, admin, "bob", [bob_lib], True)

            # Boot live WordPerch 2.0 server, claim owner, connect Kavita, prepare Alice's book.
            state_dir = root / "v2-state"
            assets_dir = root / "v2-assets"
            key_file = root / "v2-key.tink"
            cli_env = {
                **os.environ,
                "WORDPERCH_STATE_DIR": str(state_dir),
                "WORDPERCH_ASSETS_DIR": str(assets_dir),
                "WORDPERCH_KEY_FILE": str(key_file),
            }
            subprocess.run([str(EXEC), "admin", "init-key"], env=cli_env, check=True, capture_output=True)
            claim = subprocess.run([str(EXEC), "admin", "claim"], env=cli_env, check=True, capture_output=True, text=True).stdout.strip()

            port1 = free_port()
            proc, wp1 = start_wp(state_dir, assets_dir, key_file, port1)
            _, owner_cookie = wp1.request("setup/claim", body={"name": "Cutover Owner", "code": claim}, status=201)
            wp1.request("admin/library", session=owner_cookie, body={"origin": f"http://127.0.0.1:{kavita_port}", "authKey": owner_key})

            alice_profile, alice_cookie = wp1.request("auth/kavita", body={"key": alice_key})
            bob_profile, bob_cookie = wp1.request("auth/kavita", body={"key": bob_key})
            alice_books = wp1.request("books", session=alice_cookie)[0]["books"]
            assert len(alice_books) == 1, alice_books
            prepared, _ = wp1.request(f"books/{alice_books[0]['id']}/prepare", session=alice_cookie, body={})
            edition_id = prepared["editionId"]
            assert prepared["sourceSha256"] == digest(harbor_src)

            # Stop live server cleanly for operator cutover maintenance window.
            proc.terminate()
            proc.wait(timeout=15)
            proc = None

            # Create populated V1 snapshot ZIP and execute full operator cutover commands.
            v1_src = data / "legacy" / "populated"
            v1_zip = root / "v1-populated.zip"
            snapshot(v1_src / "library.sqlite3", v1_src / "vault", v1_zip)

            def run_legacy(*args):
                res = subprocess.run([str(EXEC), "legacy", *args], env=cli_env, capture_output=True, text=True, check=True, timeout=20)
                return json.loads(res.stdout.strip().splitlines()[-1])

            inv = run_legacy("inventory", str(v1_zip))
            dry = run_legacy("dry-run", str(v1_zip))
            assert dry["inventory"]["archiveSha256"] == inv["archiveSha256"]

            sel = root / "selection.json"
            sel.write_text(json.dumps({
                "archiveSha256": inv["archiveSha256"],
                "record": 1,
                "reader": alice_profile["id"],
                "edition": edition_id,
                "href": "chapter-1.xhtml",
                "offset": 4,
                "quote": "red bird",
                "expectedRevision": 0,
            }))
            bm = run_legacy("apply-bookmark", str(v1_zip), str(sel))
            assert bm["checkpoint"] == {"href": "chapter-1.xhtml", "offset": 4, "revision": 1}, bm

            sel.write_text(json.dumps({
                "archiveSha256": inv["archiveSha256"],
                "reader": alice_profile["id"],
                "edition": edition_id,
                "href": "chapter-1.xhtml",
                "note": "10000000-0000-4000-8000-000000000001",
                "offset": 0,
            }))
            note_res = run_legacy("apply-note", str(v1_zip), str(sel))
            assert note_res["revisions"] == 2, note_res

            sel.write_text(json.dumps({"archiveSha256": inv["archiveSha256"], "reader": alice_profile["id"]}))
            assets_res = run_legacy("apply-assets", str(v1_zip), str(sel))
            assert assets_res["markdownImported"] == 1 and assets_res["boardsImported"] == 1 and assets_res["recordingsImported"] == 1, assets_res

            for origin_name in ("web", "iphone"):
                outbox_file = v1_src / "device-inputs" / f"{origin_name}.json"
                sel.write_text(json.dumps({
                    "origin": origin_name,
                    "reader": alice_profile["id"],
                    "payloadSha256": digest(outbox_file),
                }))
                run_legacy("apply-outbox", str(outbox_file), str(sel))

            reconciled = run_legacy("reconcile", str(v1_zip))
            assert reconciled["totalUnaccounted"] == 0, reconciled

            # Take post-cutover matched backup and restore into a fresh state directory (disaster-recovery rehearsal).
            backup_dir = root / "post-cutover-backup"
            restored_state = root / "restored-state"
            subprocess.run([str(EXEC), "backup", "create", str(backup_dir)], env=cli_env, check=True, capture_output=True)
            subprocess.run([str(EXEC), "backup", "restore", str(backup_dir), str(restored_state)], env=cli_env, check=True, capture_output=True)

            # Boot live WordPerch 2.0 on the RESTORED state directory and verify live Web + TV HTTP readback!
            port2 = free_port()
            proc2, wp2 = start_wp(restored_state, assets_dir, key_file, port2)
            _, alice_cookie2 = wp2.request("auth/kavita", body={"key": alice_key})
            _, bob_cookie2 = wp2.request("auth/kavita", body={"key": bob_key})

            # 1. Migrated bookmark live readback.
            progress, _ = wp2.request(f"editions/{edition_id}/progress", session=alice_cookie2)
            assert progress == {"href": "chapter-1.xhtml", "offset": 4, "revision": 1}, progress
            wp2.request(f"editions/{edition_id}/progress", session=bob_cookie2, status=404)

            # 2. Migrated structured study note + full revision history live readback.
            notes, _ = wp2.request(f"editions/{edition_id}/study-notes", session=alice_cookie2)
            assert len(notes) == 1 and notes[0]["question"] == "The red bird" and notes[0]["revision"] == 2, notes
            history, _ = wp2.request(f"editions/{edition_id}/study-notes/{notes[0]['id']}/history", session=alice_cookie2)
            assert [h["revision"] for h in history] == [2, 1], history
            wp2.request(f"editions/{edition_id}/study-notes", session=bob_cookie2, status=404)

            # 3. Live Apple TV+ Cinema Home readback showing migrated bookmark progress, notes, AND boards!
            pair, _ = wp2.request("pairings", body={"name": "Cutover TV"}, status=201)
            wp2.request(f"pairings/{pair['id']}/approve", session=alice_cookie2, body={"code": pair["code"]}, status=204)
            _, tv_cookie = wp2.request(f"pairings/{pair['id']}/exchange", body={"proof": pair["proof"]})

            tv_home, _ = wp2.request("display/home", session=tv_cookie)
            assert tv_home["featured"] is not None and tv_home["featured"]["progressPercent"] > 0, tv_home
            assert len(tv_home["notes"]) >= 2, f"Expected structured + migrated markdown notes on TV, got {tv_home['notes']}"
            assert len(tv_home["boards"]) == 1, f"Expected migrated TV board on TV Home, got {tv_home['boards']}"

            print(
                "LIVE OPERATOR V1->V2 MIGRATION CUTOVER REHEARSAL PASSED: "
                f"reconciled 100% (unaccounted=0), restored from backup, verified live Web bookmark/note history "
                f"and live TV Cinema Home ({len(tv_home['notes'])} notes, {len(tv_home['boards'])} board) with Bob denied."
            )
        finally:
            if proc is not None:
                proc.kill()
            if proc2 is not None:
                proc2.kill()
            subprocess.run(["docker", "rm", "-f", kavita_name], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


if __name__ == "__main__":
    main()
