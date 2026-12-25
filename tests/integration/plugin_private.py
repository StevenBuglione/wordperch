import base64
import hashlib
import json
import os
from pathlib import Path
import secrets
import socket
import ssl
import subprocess
import tempfile
import time
import urllib.error
import urllib.request


def create_tls(work, env):
    def openssl(*args):
        subprocess.run(["openssl", *args], check=True, cwd=work, env=env, capture_output=True)
    openssl("req", "-nodes", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
            "-keyout", "ca.key", "-out", "ca.pem", "-days", "1", "-subj", "/CN=Isolated test authority",
            "-addext", "basicConstraints=critical,CA:TRUE", "-addext", "keyUsage=critical,keyCertSign,cRLSign")
    openssl("req", "-nodes", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
            "-keyout", "server.key", "-out", "server.csr", "-subj", "/CN=localhost")
    (work / "extensions").write_text("subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n")
    openssl("x509", "-req", "-in", "server.csr", "-CA", "ca.pem", "-CAkey", "ca.key",
            "-days", "1", "-CAcreateserial", "-out", "server.pem", "-extfile", "extensions")


def account(work, env, user, secret):
    hashed = subprocess.check_output(["mkpasswd", "-m", "bcrypt", "-s"], env=env, cwd=work,
                                     input=secret + "\n", text=True)
    with (work / "users").open("a") as file:
        file.write(user + ":" + hashed.strip() + "\n")


def publish(work, env, host, users):
    from plugin_registry import CATALOG, SHELF, plugin_tool, run, wikipedia_candidate
    env = env | {"COSIGN_PASSWORD": "", "SSL_CERT_FILE": str(work / "ca.pem")}
    publisher = "publisher:" + users["publisher"]
    docker = work / ".docker"
    docker.mkdir(mode=0o700)
    auth = base64.b64encode(publisher.encode()).decode()
    (docker / "config.json").write_text(json.dumps({"auths": {host: {"auth": auth}}}))

    def execute(*args):
        return run(*args, env=env, cwd=work)

    for role in ("publisher", "verifier", "curator"):
        execute("cosign", "generate-key-pair", "--output-key-prefix", role)
    execute("cosign", "signing-config", "create", "--out", "offline.json")

    def push(path, *args, tag="latest", role="publisher"):
        output = execute("oras", "push", "--ca-file", "ca.pem", "--format", "json", f"{host}/{path}:{tag}", *args)
        digest = json.loads(output)["digest"]
        execute("cosign", "sign", "--yes", "--key", f"{role}.key", "--signing-config", "offline.json",
                "--registry-cacert", "ca.pem", f"{host}/{path}@{digest}")
        return digest

    for name, media in (
        ("instructions", "application/vnd.wordperch.agent.recipe.v1+json"),
        ("evidence", "application/vnd.in-toto+json"),
        ("blocked", "application/vnd.wordperch.plugin.blocked.v1+json"),
    ):
        body = work / f"{name}.json"
        body.write_bytes((SHELF / "blocked.json").read_bytes() if name == "blocked"
                         else json.dumps({"fixture": name}).encode())
        digest = push("school/tools", "--artifact-type", media, f"{body.name}:{media}", tag=name)
        (work / f"{name}.digest").write_text(digest)

    wasm = work / "wikipedia.wasm"
    wasm.write_bytes((SHELF / wasm.name).read_bytes())
    (work / "wasm.json").write_text("{}")
    digest = push("school/tools/wikipedia", "--config", "wasm.json:application/vnd.wasm.config.v0+json",
                  "wikipedia.wasm:application/wasm")
    private_channel(work, push, digest, wasm)
    plugin_tool("catalog", "School", work / "catalog.json", f"school/tools/wikipedia@{digest}={wasm}")
    push("school/tools", "--artifact-type", CATALOG, f"catalog.json:{CATALOG}")
    candidate = wikipedia_candidate(work)
    newer = push("school/tools/wikipedia", "--config", "wasm.json:application/vnd.wasm.config.v0+json",
                 f"{candidate.name}:application/wasm", tag="upgrade")
    plugin_tool("catalog", "School", work / "upgrade.json", f"school/tools/wikipedia@{newer}={candidate}")
    push("school/tools/upgrade", "--artifact-type", CATALOG, f"upgrade.json:{CATALOG}")


def private_channel(work, push, package, wasm):
    from plugin_registry import plugin_tool
    namespace = "school/tools"

    def publish(name, body, media, key):
        (work / f"{name}.json").write_bytes(body)
        repo = f"{namespace}/{name}"
        ref = push(repo, "--artifact-type", media, f"{name}.json:{media}", role=key)
        return {"repository": repo, "digest": ref}

    inputs = {"namespace": namespace, "revision": 1, "minimumHost": "0.1.0", "platforms": ["wasm"],
              "package": {"repository": namespace + "/wikipedia", "digest": package}}
    (work / "inputs.json").write_text(json.dumps(inputs))
    descriptor = work / "descriptor.json"
    plugin_tool("release", "prepare", work / "inputs.json", wasm, descriptor)
    body = descriptor.read_bytes()
    release = publish("release", body, "application/vnd.wordperch.plugin.release.v1+json", "publisher")
    stamp = "1" * 64
    checks = [{"check": name, "status": "passed"} for name in ["manifest", "contract", "facts@1"]]
    statement = {
        "_type": "https://in-toto.io/Statement/v1", "predicateType": "https://wordperch.org/qualification/v1",
        "subject": [{"name": "wikipedia", "digest": {"sha256": hashlib.sha256(body).hexdigest()}}],
        "predicate": {"issuedAt": 175, "expiresAt": 250, "host": stamp, "sdk": stamp, "platform": "wasm",
                      "runner": stamp, "policy": stamp, "outcomes": checks},
    }
    proof = publish("proof", json.dumps(statement).encode(), "application/vnd.in-toto+json", "verifier")
    selection = {
        "namespace": namespace, "channel": "private", "serial": 2, "issuedAt": 170, "expiresAt": 260,
        "plugins": [{"id": "wikipedia", "release": release, "evidence": [{"platform": "wasm", "statement": proof}]}],
    }
    publish("selection", json.dumps(selection).encode(), "application/vnd.wordperch.plugin.channel.v2+json", "curator")


def verify(work, host, users):
    from plugin_registry import ROOT
    lab = os.environ | {
        "WP_TEST_VERIFIER": (work / "verifier.pub").read_text(),
        "WP_TEST_CURATOR": (work / "curator.pub").read_text(),
        "WP_TEST_AUTHORITY": (work / "ca.pem").read_text(),
        "WP_TEST_PUBLISHER": (work / "publisher.pub").read_text(),
        "WP_TEST_SOURCE": host + "/school/tools",
        "WP_TEST_PASSWORD": users["reader"],
    }
    for name in ("instructions", "evidence", "blocked"):
        lab[f"WP_TEST_{name.upper()}"] = (work / f"{name}.digest").read_text()
    done = subprocess.run([ROOT / "tools/dev/cargo", "nextest", "run", "--locked", "-p", "wordperch-plugins",
                           "--test", "oci_private", "--run-ignored", "only"], cwd=ROOT, env=lab,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    for username, password in users.items():
        encoded = base64.b64encode(f"{username}:{password}".encode())
        if password.encode() in done.stdout or encoded in done.stdout:
            raise RuntimeError("A private test credential appeared in diagnostic output")
    print(done.stdout.decode(errors="replace"), end="")
    done.check_returncode()


def probe():
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        env = {"HOME": temp, "PATH": os.environ["PATH"], "XDG_CONFIG_HOME": temp}
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        create_tls(work, env)
        users = {name: secrets.token_hex(24) for name in ["reader", "publisher"]}
        for user, secret in users.items():
            account(work, env, user, secret)
        config = {
            "storage": {"rootDirectory": str(work / "registry"), "gc": False},
            "http": {
                "address": "127.0.0.1", "port": str(port),
                "tls": {"cert": str(work / "server.pem"), "key": str(work / "server.key")},
                "auth": {"htpasswd": {"path": str(work / "users")}},
                "accessControl": {"repositories": {
                    "school/**": {"policies": [
                        {"users": ["reader"], "actions": ["read"]},
                        {"users": ["publisher"], "actions": ["read", "create", "update"]},
                    ]}
                }},
            },
            "log": {"level": "error"},
        }
        (work / "config.json").write_text(json.dumps(config))
        client = ssl.create_default_context(cafile=str(work / "ca.pem"))
        def call(method, path, user=None):
            headers = {}
            if user:
                raw = f"{user}:{users[user]}".encode()
                headers["Authorization"] = "Basic " + base64.b64encode(raw).decode()
            request = urllib.request.Request(f"https://127.0.0.1:{port}/v2/{path}", headers=headers, method=method)
            try:
                with urllib.request.urlopen(request, context=client, timeout=4) as response:
                    return response.status
            except urllib.error.HTTPError as error:
                return error.code
        with subprocess.Popen(["zot", "serve", "config.json"], env=env, cwd=work, stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as server:
            try:
                for _ in range(100):
                    if server.poll() is not None:
                        raise RuntimeError("The private registry exited before startup")
                    try:
                        if call("GET", "", "reader") == 200:
                            break
                    except urllib.error.URLError:
                        pass
                    time.sleep(.08)
                else:
                    raise RuntimeError("Zot startup failed")
                checks = [("GET","school/tools/tags/list",None), ("POST","school/tools/blobs/uploads/", "reader"), ("POST","school/tools/blobs/uploads/", "publisher"),("GET","school/tools/tags/list","reader"), ("GET","elsewhere/tools/tags/list","reader")]
                statuses = [call(*check) for check in checks]
                host = f"127.0.0.1:{port}"
                publish(work, env, host, users)
                verify(work, host, users)
                assert statuses[0] in (401,403) and statuses[1] in (401,403) and statuses[2] == 202
                assert statuses[3] in (200,404) and statuses[4] in (401,403)
            finally:
                server.terminate()


if __name__ == "__main__":
    probe()
