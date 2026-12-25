"""Updates and goes back as the app does, through the server and real systemd units (#346).

tests/integration/server_manager.py runs this in each of its virtual machines. An owner's browser session asks the
server over HTTP. The server leaves a request, a path unit starts the manager, and the manager finds the version among
signed bundles in a folder. The bundles are signed here with a key made for this run.
"""
import base64
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import time

FOLDER = "/home/ada/.local/share/wordperch"
SITE = "http://127.0.0.1:8785"
PAGE = "admin/server-update"
WATCH = "wordperch-request.path"
ANSWERER = "wordperch-request.service"
PAYLOAD = "application/vnd.in-toto+json"


def signature(key, manifest):
    payload = json.dumps({
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [{"digest": {"sha256": hashlib.sha256(manifest).hexdigest()}}],
        "predicateType": "https://sigstore.dev/cosign/sign/v1",
        "predicate": {},
    })
    message = f"DSSEv1 {len(PAYLOAD)} {PAYLOAD} {len(payload)} {payload}".encode()
    signed = subprocess.run(["openssl", "dgst", "-sha256", "-sign", key], input=message, capture_output=True, check=True)
    text = {name: base64.b64encode(data).decode() for name, data in (("payload", payload.encode()), ("sig", signed.stdout))}
    return json.dumps({
        "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
        "verificationMaterial": {"publicKey": {"hint": ""}},
        "dsseEnvelope": {"payload": text["payload"], "payloadType": PAYLOAD, "signatures": [{"sig": text["sig"]}]},
    })


def signed(source, key, folder, name):
    def held(file):
        return subprocess.run(["tar", "-xOf", source, file], capture_output=True, check=True).stdout
    program = folder / "wordperch"
    if not program.exists():
        program.write_bytes(held("wordperch"))
        program.chmod(0o755)
    proof, output = folder / f"{name}.json", folder / f"signed-{name}.tar"
    proof.write_text(signature(key, held("manifest.json")))
    subprocess.run([program, "bundle", "sign", "--file", source, "--signature", proof, "--output", output], check=True,
                   capture_output=True)
    return output


def ask(machine, method="GET", path=PAGE, body=None, expected=200, origin=SITE):
    text = machine.run(f"curl -s -X {method} -b cookies -H 'Origin: {origin}' -H 'Content-Type: application/json' "
                       f"-w '\\n%{{http_code}}' -d @- {SITE}/api/v2/{path}", stdin=json.dumps(body) if body else "")
    answer, status = text.rsplit("\n", 1)
    assert int(status) == expected, text
    return json.loads(answer)


def follow(machine, version, state, seconds=300):
    """Asks again and again, as the page does, through the time the server is away."""
    seen, deadline = [], time.monotonic() + seconds
    while time.monotonic() < deadline:
        text = machine.run(f"curl -s -m 5 -b cookies {SITE}/api/v2/{PAGE} || true")
        change = (json.loads(text) if text.startswith("{") else {}).get("change")
        now = change["state"] if change else "away"
        if not seen or seen[-1] != now:
            seen.append(now)
        if now == state:
            assert change["version"] == version, change
            return seen, change
        assert now not in ("done", "wentBack", "refused"), change
        time.sleep(.3)
    raise AssertionError(seen)


def begins(machine):
    version = ask(machine)["latest"]
    ask(machine, "POST", body={"version": version}, expected=202)
    return version


def left_alone(machine, wp, build, request):
    """A request the server would never make is thrown away by the unit that hears it."""
    machine.run(f"umask 077; cat > {FOLDER}/updates/request.new && mv {FOLDER}/updates/request.new "
                f"{FOLDER}/updates/request.json", stdin=request)
    machine.run(f"for i in $(seq 100); do [ -e {FOLDER}/updates/request.json ] || exit 0; sleep .2; done; exit 1")
    machine.run(f"while systemctl --user is-active -q {ANSWERER}; do sleep .2; done; systemctl --user is-active {WATCH}")
    wp.healthy(build, 40)


def sends(machine, files, names):
    with tempfile.TemporaryDirectory(prefix="wordperch-346-") as work:
        work = Path(work)
        key, public = work / "key.pem", work / "key.pub"
        subprocess.run(["openssl", "ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", key], check=True)
        subprocess.run(["openssl", "ec", "-in", key, "-pubout", "-out", public], check=True, capture_output=True)
        machine.send(public, "key.pub")
        machine.run("mkdir -p new-versions")
        for name in names:
            file = signed(files[name][0], key, work, name)
            machine.send(file, f"signed-{name}.tar")
            file.unlink()


def check(machine, wp, files, sign_in, new_database=True):
    sends(machine, files, ("one", "two", "three", "broken"))
    one, two, three, broken = (files[name][1] for name in ("one", "two", "three", "broken"))
    machine.run("rm -f wordperch && tar -xf signed-one.tar wordperch")
    wp.command = "./wordperch"
    wp.ask("install --file signed-one.tar --key key.pub")
    wp.command = "~/.local/bin/wordperch"
    machine.run("rm wordperch")
    sign_in()

    assert ask(machine)["install"] != "managed"
    machine.run("mv signed-two.tar new-versions/ && cp three.tar new-versions/unsigned.tar && cp one.tar new-versions/")
    offer = wp.ask("updates --from new-versions")
    assert offer["newer"]["build"] == two, offer
    page = ask(machine)
    version = page["latest"]
    assert (page["install"], page["newer"], page["automatic"]) == ("managed", True, True), page
    choice = {"version": version}
    assert ask(machine, "POST", body=choice, expected=403, origin="https://elsewhere.invalid")["code"]
    ask(machine, "POST", body={**choice, "file": "/home/ada/three.tar"}, expected=400)
    for more in ({"release": "/home/ada/three.tar"}, {"release": offer["newer"]["name"], "file": "/home/ada/three.tar"},
                 {"release": offer["newer"]["name"], "command": "touch evil"}):
        left_alone(machine, wp, one, json.dumps({"format": 1, "id": "0" * 32, "asks": "update", "automatic": False, **more}))
    left_alone(machine, wp, one, "{")

    ask(machine, "POST", body=choice, expected=202)
    seen, _ = follow(machine, version, "done")
    assert {"preparing", "trying"} & set(seen) and seen[-1] == "done", seen
    print(f"{machine.system}: the page showed", *seen, flush=True)
    wp.healthy(two, 40)
    page = ask(machine)
    assert not page["newer"] and page["back"]["keepsWriting"], page
    ask(machine, "POST", f"{PAGE}/back", {"version": page["back"]["version"]}, expected=202)
    follow(machine, page["back"]["version"], "done")
    wp.healthy(one, 40)

    machine.run("mv signed-broken.tar new-versions/")
    assert wp.ask("updates")["newer"]["build"] == broken
    version = begins(machine)
    _, change = follow(machine, version, "wentBack")
    assert change["problem"]["code"] == "rehearsal_failed", change
    wp.healthy(one, 40)

    machine.run("rm new-versions/signed-broken.tar && mv signed-three.tar new-versions/ && sync")
    assert wp.ask("updates")["newer"]["build"] == three
    version = begins(machine)
    machine.run(f"until grep -Eq '\"step\": ?\"(start|ready)\"' {FOLDER}/operation.json; do sleep .01; done")
    machine.cut_power()
    wp.settle()
    wp.healthy(three, 40)
    follow(machine, version, "done")
    assert ask(machine)["back"]["keepsWriting"] != new_database

    wp.ask("uninstall --delete-data --confirm wordperch")
    machine.run(f"test ! -e {FOLDER} && test -s new-versions/signed-two.tar && ! systemctl --user is-active {WATCH}")
    machine.run("rm -r new-versions && rm -f signed-one.tar cookies key.pub")
