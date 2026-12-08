"""Write a synthetic SQLite snapshot on one host or verify it on another."""
from hashlib import sha256
from pathlib import Path
import json
import socket
import subprocess
import sys
from urllib.request import Request, urlopen
from uuid import uuid4


def docker(*args):
    return subprocess.check_output(["docker", *args], text=True, timeout=90).strip()


def main(mode, image, folder):
    image_id = docker("image", "inspect", "--format", "{{.Id}}", image)
    platform = docker("image", "inspect", "--format", "{{.Architecture}}", image)
    folder.mkdir(exist_ok=(mode == "read"), parents=True)
    frozen = folder / "snapshot" / "wordperch.sqlite3"
    volume = "wordperch-portability-" + uuid4().hex[:12]
    container = volume
    docker("volume", "create", volume)
    state = "/var/lib/wordperch/state"
    bind = f"type=bind,source={folder.resolve()},target=/exchange"
    common = ["--pull", "never", "--mount", f"type=volume,source={volume},target={state}",
              "--mount", bind + (",readonly" if mode == "read" else "")]
    owner = "Portable release fixture"
    try:
        if mode == "read":
            proof = json.loads((folder / "proof.json").read_text())
            assert proof["sha256"] == sha256(frozen.read_bytes()).hexdigest()
            assert proof["imageId"].startswith("sha256:")
            docker("run", "--rm", "--user", "0", *common, image, "sh", "-eu", "-c",
                   "wordperch backup restore /exchange/snapshot /tmp/restored && "
                   "mv /tmp/restored/wordperch.sqlite3 /var/lib/wordperch/state/ && "
                   "chown 10001:10001 /var/lib/wordperch/state/wordperch.sqlite3")
        with socket.socket() as reserved:
            reserved.bind(("127.0.0.1", 0))
            port = reserved.getsockname()[1]
        docker("run", "-d", "--name", container, *common, "--publish", f"127.0.0.1:{port}:8785",
               "--env", f"WORDPERCH_LOCAL_PORT={port}", image)
        origin = f"http://127.0.0.1:{port}"
        subprocess.run(["curl", "-fsS", "--retry", "20", "--retry-all-errors", "--retry-delay", "1",
                        "--max-time", "2", origin + "/health/ready"], stdout=subprocess.DEVNULL, check=True, timeout=60)
        with urlopen(origin + "/api/v2/setup/status", timeout=5) as response:
            assert json.load(response)["state"] == ("owner_exists" if mode == "read" else "claim_required")
        action = "recover" if mode == "read" else "claim"
        code = docker("exec", container, "wordperch", "admin", action)
        request = Request(origin + "/api/v2/setup/claim", method="POST",
                          headers={"Origin": origin, "Content-Type": "application/json"},
                          data=json.dumps({"code": code, "name": owner}).encode())
        with urlopen(request, timeout=5) as response:
            assert response.status == 201 and json.load(response)["state"] == "owner_ready"
            cookie = response.headers["Set-Cookie"].split(";", 1)[0]
        with urlopen(Request(origin + "/api/v2/me", headers={"Cookie": cookie}), timeout=5) as response:
            assert json.load(response)["name"] == owner
        if mode == "write":
            docker("exec", container, "wordperch", "backup", "create", "/tmp/snapshot")
            # Export owner-only bytes through Docker for upload by the runner user.
            target = folder / "upload"
            target.mkdir()
            docker("cp", container + ":/tmp/snapshot", str(target))
            snapshot = target / "snapshot" / "wordperch.sqlite3"
            proof = {"platform": platform, "imageId": image_id, "sha256": sha256(snapshot.read_bytes()).hexdigest()}
            (target / "proof.json").write_text(json.dumps(proof) + "\n")
        else:
            assert proof["sha256"] == sha256(frozen.read_bytes()).hexdigest()
            print(json.dumps({"sourceArchitecture": proof["platform"], "destinationArchitecture": platform,
                              "sourceSnapshotSha256": proof["sha256"], "destinationImageId": image_id}))
    finally:
        subprocess.run(["docker", "rm", "-f", container], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
        docker("volume", "rm", volume)


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in {"write", "read"}:
        raise SystemExit("Usage: portable_restore.py write|read <local-image> <fixture-directory>")
    main(sys.argv[1], sys.argv[2], Path(sys.argv[3]))
