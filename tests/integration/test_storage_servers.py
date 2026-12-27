import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
# Backup copies on two real S3-compatible servers (#326): Garage and Versity Gateway, both open source and built by
# nixpkgs. Each starts here on a free local port with a new, empty folder and a made-up key, and is stopped at the end.
# No outside account or bucket is used. The checks themselves are Rust tests that are ignored elsewhere:
# `real` in crates/plugins/tests/backup_storage.rs and `real` in crates/server/tests/restores.rs. Each does one thing on
# one server, so none comes near the time limit of a test on a busy machine.
import json
import os
import pwd
import re
import secrets
import shutil
import socket
import subprocess
import tempfile
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
HOME = pathlib.Path(pwd.getpwuid(os.getuid()).pw_dir)
BUCKET, SMALL = "wordperch-test", "wordperch-small"


def outside_home():
    """The build cache and Nix settings, which the sealed home hides. They hold no accounts or keys."""
    return {**os.environ, "CARGO_HOME": os.environ.get("CARGO_HOME", str(HOME / ".cargo")),
            "XDG_CACHE_HOME": str(HOME / ".cache"), "XDG_CONFIG_HOME": str(HOME / ".config")}


def free_port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


class Server:
    def __init__(self, name, command, port, folder, **environment):
        self.name, self.port, self.log = name, port, folder / f"{name}.log"
        with self.log.open("wb") as log:
            self.process = subprocess.Popen(command, cwd=folder, stdout=log, stderr=log,
                                            env={"PATH": os.environ["PATH"], "HOME": str(folder), **environment})

    def ready(self):
        until = time.monotonic() + 30
        while time.monotonic() < until:
            if self.process.poll() is not None:
                break
            try:
                socket.create_connection(("127.0.0.1", self.port), 1).close()
                return
            except OSError:
                time.sleep(0.1)
        raise AssertionError(f"{self.name} didn't start:\n{self.log.read_text(errors='replace')}")

    def stop(self):
        self.process.terminate()
        try:
            self.process.wait(10)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()


def garage(program, folder):
    port, rpc = free_port(), free_port()
    settings = folder / "garage.toml"
    settings.write_text(f"""
metadata_dir = "{folder}/meta"
data_dir = "{folder}/data"
db_engine = "sqlite"
replication_factor = 1
rpc_bind_addr = "127.0.0.1:{rpc}"
rpc_public_addr = "127.0.0.1:{rpc}"
rpc_secret = "{secrets.token_hex(32)}"
[s3_api]
s3_region = "garage"
api_bind_addr = "127.0.0.1:{port}"
""")
    server = Server("garage", [program, "-c", settings, "server"], port, folder, RUST_LOG="garage=warn")

    def ask(*args):
        done = subprocess.run([program, "-c", settings, *args], cwd=folder, capture_output=True, text=True, timeout=30,
                              env={"PATH": os.environ["PATH"], "HOME": str(folder)})
        if done.returncode:
            raise AssertionError(f"garage {args}: {done.stderr}")
        return done.stdout

    try:
        server.ready()
        node = ask("node", "id", "-q").split("@")[0].strip()
        ask("layout", "assign", "-z", "local", "-c", "10G", node)
        ask("layout", "apply", "--version", "1")
        key = ask("key", "create", "test")
        key_id, secret = (re.search(rf"^{name}:\s*(\S+)", key, re.MULTILINE).group(1) for name in ("Key ID", "Secret key"))
        for bucket in (BUCKET, SMALL):
            ask("bucket", "create", bucket)
            ask("bucket", "allow", "--read", "--write", bucket, "--key", key_id)
        ask("bucket", "set-quotas", "--max-size", "12MiB", SMALL)
    except BaseException:
        server.stop()
        raise
    place = {"address": f"http://127.0.0.1:{port}", "bucket": BUCKET, "region": "garage", "keyId": key_id,
             "secret": secret}
    return server, {"garage": place, "garage-small": {**place, "bucket": SMALL}}


def versity(program, folder):
    port = free_port()
    (folder / "files" / BUCKET).mkdir(parents=True)
    key_id, secret = "WORDPERCHTEST" + secrets.token_hex(4).upper(), secrets.token_urlsafe(30)
    server = Server("versitygw", [program, "--port", f"127.0.0.1:{port}", "--region", "eu-test-1", "posix",
                                  folder / "files"], port, folder, ROOT_ACCESS_KEY=key_id, ROOT_SECRET_KEY=secret)
    try:
        server.ready()
    except BaseException:
        server.stop()
        raise
    return server, {"versity": {"address": f"http://127.0.0.1:{port}", "bucket": BUCKET, "region": "eu-test-1",
                                "keyId": key_id, "secret": secret}}


@unittest.skipUnless(shutil.which("nix"), "Nix provides the storage servers")
class RealStorage(unittest.TestCase):
    def test_copies_are_made_and_brought_back_on_two_real_servers(self):
        flake = subprocess.run([ROOT / "tools/dev/rust-flake", "shell"], check=True, capture_output=True, text=True,
                               env=outside_home()).stdout.strip()
        built = subprocess.run(["nix", "build", "--no-link", "--print-out-paths", f"{flake}#storage-servers"], check=True,
                               stdout=subprocess.PIPE, text=True, env=outside_home(), timeout=900).stdout.strip()
        with tempfile.TemporaryDirectory(prefix="wordperch-storage-") as temporary:
            root, running, places = pathlib.Path(temporary), [], {}
            try:
                for name, start in (("garage", garage), ("versitygw", versity)):
                    (root / name).mkdir()
                    server, place = start(f"{built}/bin/{name}", root / name)
                    running.append(server)
                    places.update(place)
                told = root / "places.json"
                told.write_text(json.dumps(places))
                cargo = ["cargo"] if os.environ.get("WORDPERCH_RUST_SHELL") else [str(ROOT / "tools/dev/cargo")]
                checked = subprocess.run(
                    # The whole workspace, like the gate's other tests: naming packages would build them all again.
                    [*cargo, "nextest", "run", "--locked", "--workspace",
                     "--test", "backup_storage", "--test", "restores", "--run-ignored", "only", "real::"],
                    cwd=ROOT, capture_output=True, text=True, timeout=1500,
                    env={**outside_home(), "WORDPERCH_TEST_STORAGES": str(told)})
                logs = "\n".join(server.log.read_text(errors="replace")[-2000:] for server in running)
                self.assertEqual(checked.returncode, 0, f"{checked.stdout}\n{checked.stderr}\n{logs}")
                self.assertRegex(checked.stderr, r"9 tests run: 9 passed")
                print(*re.findall(r"PASS \[.*", checked.stderr), sep="\n")
                for place in places.values():
                    self.assertNotIn(place["secret"], checked.stdout + checked.stderr)
            finally:
                for server in running:
                    server.stop()


if __name__ == "__main__":
    unittest.main()
