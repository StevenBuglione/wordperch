#!/usr/bin/env python3
"""Check the installed Codex protocol offline. Never open a thread or an audio stream."""
import hashlib
import os
import json
from pathlib import Path
import selectors
import subprocess
from tempfile import TemporaryDirectory
import time
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).


APP_VERSION = (Path(__file__).resolve().parents[2] / "gradle/wordperch-version.txt").read_text().strip()
PIN = "3a06dba71debee8e224a2456767df20081b94478eae5341af05a8ba5f132885f"


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def sandbox(output=None):
    # Keep the exact reviewed Nix store build usable after a system upgrade.
    # An explicit path must pass the same immutable-store and digest checks.
    binary = Path(os.environ.get("WORDPERCH_VOICE_CLI", "/run/current-system/sw/bin/codex")).resolve(strict=True)
    with binary.open("rb") as handle:
        require(binary.is_relative_to("/nix/store") and hashlib.file_digest(handle, "sha256").hexdigest() == PIN,
                "Review the installed Codex version and protocol before updating the pin.")
    return ["bwrap", "--unshare-all", "--new-session", "--die-with-parent", "--clearenv",
            "--tmpfs", "/tmp", "--dev", "/dev", "--proc", "/proc", "--dir", "/home/check/.codex",
            "--dir", "/work", "--chdir", "/work", "--setenv", "HOME", "/home/check",
            "--setenv", "CODEX_HOME", "/home/check/.codex", "--setenv", "PATH", "/bin",
            "--ro-bind", str(binary), "/bin/codex",
            *(["--bind", output, "/schemas"] if output else []), "/bin/codex"]


def check_schema(experimental):
    """Generate in an empty writable directory. No host account or workspace is mounted."""
    with TemporaryDirectory() as output:
        subprocess.run([*sandbox(output), "app-server", "generate-json-schema", "--out", "/schemas",
                        *(["--experimental"] if experimental else [])],
                       check=True, timeout=20, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

        def schema(name):
            file = (Path(output) / (name + ".json")).resolve(strict=True)
            require(file.is_relative_to(output), "Invalid schema path.")
            return json.loads(file.read_bytes())

        def methods(name):
            return {item["properties"]["method"]["enum"][0] for item in schema(name)["oneOf"]}

        prefix = "thread/realtime/"
        calls = {prefix + method for method in ("start", "stop", "listVoices", "appendAudio", "appendSpeech")}
        requests = methods("ClientRequest")
        # Managed browser login is a different grant from WordPerch's Responses trial.
        # Check the protocol shape only. Never send a login, usage or billing request.
        account = {"account/" + name for name in ("login/start", "login/cancel", "logout", "read",
                                                  "rateLimits/read", "usage/read")}
        require(account <= requests, "Review the managed account lifecycle.")
        for message, required in (("Params", {"type"}), ("Response", {"type", "authUrl", "loginId"})):
            choices = schema("v2/LoginAccount" + message)["oneOf"]
            managed = [item for item in choices if item["properties"]["type"]["enum"] == ["chatgpt"]]
            require(len(managed) == 1 and set(managed[0]["required"]) == required,
                    "Review managed ChatGPT browser login.")
            if message == "Params":
                require(managed[0]["properties"]["useHostedLoginSuccessPage"]["type"] == "boolean",
                        "Review the managed login completion page.")
        cancel = schema("v2/CancelLoginAccountResponse")
        require(set(schema("v2/CancelLoginAccountParams")["required"]) == {"loginId"} and
                set(cancel["required"]) == {"status"} and
                set(cancel["definitions"]["CancelLoginAccountStatus"]["enum"]) == {"canceled", "notFound"},
                "Review managed sign-in cancellation before reporting sign-out.")
        scope = schema("v2/NullableGetAccountTokenUsageParams")["definitions"]["GetAccountTokenUsageParams"]
        usage = schema("v2/GetAccountTokenUsageResponse")["definitions"]["ThreadUsage"]
        require("threadId" in scope["properties"] and
                {"estimatedUsageCreditsMicros", "threadId"} <= set(usage["required"]) and
                usage["properties"]["estimatedUsageCreditsMicros"]["type"] == "integer",
                "Review thread-scoped usage before showing a voice estimate.")
        if not experimental:
            require(calls.isdisjoint(requests), "The stable realtime protocol has changed.")
            return
        require(calls <= requests, "Experimental realtime calls are missing.")
        notices = {prefix + name for name in ("started", "sdp", "error", "closed", "outputAudio/delta")}
        require(notices <= methods("ServerNotification"), "Missing realtime notifications.")
        start = schema("v2/ThreadRealtimeStartParams")
        definitions = start["definitions"]
        require("v3" in definitions["RealtimeConversationVersion"]["enum"] and
                "audio" in definitions["RealtimeOutputModality"]["enum"], "Missing v3 audio.")
        transports = definitions["ThreadRealtimeStartTransport"]["oneOf"]
        require(any("webrtc" in item["properties"]["type"]["enum"] and "sdp" in item["required"]
                    for item in transports), "Missing WebRTC offer.")
        # No implicit workspace context, automatic narration or tail forwarding.
        for option in ("includeStartupContext", "clientManagedHandoffs", "flushTranscriptTailOnSessionEnd",
                       "delegationAckFiller", "backendReasoningStatus"):
            require("boolean" in start["properties"][option]["type"], "Review context and handoff options.")
        require(set(start["required"]) == {"threadId", "outputModality"},
                "Review new required realtime session arguments.")


def check_voices(cmd, experimental):
    process = subprocess.Popen([*cmd, "app-server", "--listen", "stdio://"], stdin=subprocess.PIPE,
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, bufsize=0)
    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ)
    try:
        def send(packet):
            process.stdin.write(json.dumps(packet).encode() + b"\n")

        def receive(number):
            end = time.monotonic() + 10
            for _ in range(100):
                require(selector.select(max(0, end - time.monotonic())), "App Server timed out.")
                data = process.stdout.readline(65537)
                require(data and len(data) <= 65536, "Malformed App Server response.")
                packet = json.loads(data)
                if packet.get("id") == number:
                    return packet
            raise RuntimeError("No matching response.")

        send({"id": 1, "method": "initialize", "params": {
            "clientInfo": {"name": "wordperch", "title": "WordPerch", "version": APP_VERSION},
            "capabilities": {"experimentalApi": experimental}}})
        require("result" in receive(1), "App Server initialization failed.")
        send({"method": "initialized"})
        send({"id": 2, "method": "account/read", "params": {"refreshToken": False}})
        require(receive(2)["result"]["account"] is None, "The test profile is not empty.")
        send({"id": 3, "method": "thread/realtime/listVoices", "params": {}})
        reply = receive(3)
        if not experimental:
            require("error" in reply and "experimental" in reply["error"]["message"].lower(),
                    "The stable voice interface has changed. Review it again.")
            return 0
        voices = reply["result"]["voices"]["v3"]
        require(0 < len(voices) <= 100 and len(voices) == len(set(voices)), "Unexpected voice catalog.")
        return len(voices)
    finally:
        selector.close()
        process.stdin.close()
        process.terminate()
        try:
            process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
        process.stdout.close()


def main():
    cmd = sandbox()
    version = subprocess.check_output([*cmd, "--version"], timeout=8, text=True).strip()
    require(version == "codex-cli 0.177.4", "Unexpected Codex version.")
    check_schema(False)
    check_schema(True)
    check_voices(cmd, False)
    count = check_voices(cmd, True)
    print(f"{version} • isolated stdio • managed login schema • stable method refused • experimental WebRTC schema • {count} v3 voice options")
    print("No account, network, microphone, thread or live session. Entitlement and billing remain untested.")


if __name__ == "__main__":
    lab_state.start()
    main()
