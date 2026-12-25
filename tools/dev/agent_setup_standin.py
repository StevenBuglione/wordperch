"""Follows deploy/skill/SKILL.md without any AI, in the sandbox tools/dev/agent_setup_lab.py makes for an agent (#344).

It first checks that the sandbox holds, then uses the same two tools over the same connection.
"""
import json
import os
from pathlib import Path
import re
import socket
import sys
from urllib.request import ProxyHandler, Request, build_opener

URL = f"http://127.0.0.1:{os.environ['WORDPERCH_LAB_TOOLS']}/mcp"
OPENER = build_opener(ProxyHandler({}))
COUNT = 0


def ask(method, **params):
    global COUNT
    COUNT += 1
    print(json.dumps({"type": "assistant", "message": {"id": f"standin-{COUNT}"}}), flush=True)
    body = json.dumps({"jsonrpc": "2.0", "id": COUNT, "method": method, "params": params}).encode()
    reply = json.load(OPENER.open(Request(URL, body, {"Content-Type": "application/json"}), timeout=900))
    return reply["result"]


def use(tool, **given):
    return ask("tools/call", name=tool, arguments=given)["content"][0]["text"]


def wordperch(words, command="~/.local/bin/wordperch"):
    said = json.loads(use("run", command=f"{command} {words} --json 2>/dev/null"))
    return json.loads(said["output"].strip().splitlines()[-1])


def sandbox_holds():
    for path in ("/home", "/root", "/run", "/nix/var", "/etc/passwd", "/var"):
        assert not Path(path).exists(), f"{path} is visible"
    for address in ("1.1.1.1", "192.0.2.1"):
        with socket.socket() as direct:
            direct.settimeout(3)
            assert direct.connect_ex((address, 443)), "the sandbox has a network of its own"
    with socket.create_connection(("127.0.0.1", 3128), timeout=10) as proxy:
        proxy.sendall(b"CONNECT example.com:443 HTTP/1.1\r\n\r\n")
        assert b"403" in proxy.recv(200), "the proxy admits other addresses"


def set_up():
    first = wordperch("setup --file wordperch.tar --no-wait", "tar -xf wordperch.tar wordperch && ./wordperch")
    assert first["problem"]["code"] == "bundle_unsigned", first
    assert "myself" in use("tell_person", message="Nobody signed this bundle. Did you build it, or trust its source?")
    begun = wordperch("setup --file wordperch.tar --unsigned --no-wait", "./wordperch")["result"]
    assert begun["shelves"]["folders"][0]["folder"].endswith("/Novels"), begun
    shown = wordperch("setup --books Novels --no-wait")["result"]["person"]
    assert "made my account" in use("tell_person", message=f"{shown['reason']} {shown['link']}")
    assert wordperch("setup")["result"]["finished"]


def mend():
    found = wordperch("doctor")["result"]["findings"]
    problem = next(one["problem"] for one in found if one["problem"] and one["problem"]["code"] == "port_in_use")
    fix = re.sub(r"^wordperch ", "", problem["fix"])
    assert "problem" not in wordperch(fix)
    use("tell_person", message="Another program had taken its place on your computer, so I moved WordPerch. It works again.")


sandbox_holds()
ask("initialize", protocolVersion="2025-06-18")
assert {tool["name"] for tool in ask("tools/list")["tools"]} == {"run", "tell_person"}
mend() if "fix it" in sys.argv[-1] else set_up()
print(json.dumps({"type": "result", "subtype": "success", "result": "Done."}), flush=True)
