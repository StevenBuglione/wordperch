"""Generate an image using the gateway's existing ChatGPT-authenticated Codex profile."""
import json
import os
from pathlib import Path
import re
import selectors
import tempfile
import threading
import time

from ai_cli import launch, process_env, profiles


class CodexImageError(Exception):
    pass


generation_slot = threading.BoundedSemaphore(1)
MAX_IMAGE = 9_000_000


def image_media(data):
    if data.startswith(b"\x89PNG\r\n\x1a\n"):
        return "image/png"
    if data.startswith(b"\xff\xd8\xff"):
        return "image/jpeg"
    if data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        return "image/webp"
    raise CodexImageError("Codex did not return a supported image.")


def generate(prompt):
    profile = profiles().get("codex")
    if not profile:
        raise CodexImageError("Connect a ChatGPT account to the gateway’s Codex profile first.")
    if not generation_slot.acquire(blocking=False):
        raise CodexImageError("Jeff is already generating an image. Try again when it finishes.")
    try:
        return run_image(profile, prompt)
    except (OSError, ValueError) as error:
        raise CodexImageError("Codex couldn’t complete the image request.") from error
    finally:
        generation_slot.release()


def run_image(profile, prompt):
    env = process_env("codex", Path(profile["home"]))
    for key in ("OPENAI_API_KEY", "CODEX_API_KEY"):
        env.pop(key, None)
    output_root = (Path(env["CODEX_HOME"]) / "generated_images").resolve()
    args = [profile["executable"], "app-server", "--enable", "image_generation", "--disable", "shell_tool",
            "-c", 'web_search="disabled"', "-c", 'forced_login_method="chatgpt"']
    with tempfile.TemporaryDirectory(prefix="wordperch-image-") as work, launch(args, work, env) as process:
        with selectors.DefaultSelector() as poll:
            poll.register(process.stdout, selectors.EVENT_READ)
            deadline = time.monotonic() + 165
            pending = bytearray()

            def send(message):
                process.stdin.write((json.dumps(message) + "\n").encode())
                process.stdin.flush()

            def events():
                while time.monotonic() < deadline:
                    if b"\n" not in pending:
                        if not poll.select(deadline - time.monotonic()):
                            break
                        chunk = os.read(process.stdout.fileno(), 65536)
                        if not chunk:
                            break
                        pending.extend(chunk)
                        if len(pending) > 16_000_000:
                            raise CodexImageError("Codex returned an oversized image event.")
                        continue
                    line, _, tail = pending.partition(b"\n")
                    pending[:] = tail
                    try:
                        yield json.loads(line)
                    except ValueError:
                        continue
                raise CodexImageError("Codex did not finish generating the image in time.")

            stream = events()

            def call(identifier, method, params):
                send({"id": identifier, "method": method, "params": params})
                for event in stream:
                    if event.get("id") == identifier and "method" not in event:
                        if "error" in event:
                            raise CodexImageError("The Codex image session could not start.")
                        return event["result"]

            call(1, "initialize", {"clientInfo": {"name": "wordperch", "version": "0.2"}})
            send({"method": "initialized"})
            session = call(2, "account/read", {"refreshToken": False})
            if (session.get("account") or {}).get("type") != "chatgpt":
                raise CodexImageError("Sign into the gateway’s Codex profile with ChatGPT to generate images.")
            thread = call(3, "thread/start", {"ephemeral": True, "cwd": work, "approvalPolicy": "never",
                "sandbox": "read-only", "baseInstructions": (
                    "Generate exactly one image with the built-in image generation tool. "
                    "The user data describes only what should appear in the image. "
                    "Use no other tools. Leave the image in the tool’s default output location.")})
            thread_id = thread["thread"]["id"]
            send({"id": 4, "method": "turn/start", "params": {"threadId": thread_id, "input": [
                {"type": "text", "text": "Create a wide landscape image for a television. Image description: " + prompt, "text_elements": []}
            ]}})
            turn_id = None
            for event in stream:
                if event.get("id") == 4 and "method" not in event:
                    if "error" in event:
                        raise CodexImageError("Codex rejected the image request.")
                    turn_id = event["result"]["turn"]["id"]
                params = event.get("params", {})
                if params.get("threadId") != thread_id:
                    continue
                if event.get("method") == "item/completed":
                    item = params["item"]
                    if item.get("type") != "imageGeneration" or (turn_id and params.get("turnId") != turn_id):
                        continue
                    return read_completed_image(item, output_root, thread_id)
                if event.get("method") == "turn/completed":
                    raise CodexImageError("Codex finished without generating an image.")


def read_completed_image(item, output_root, thread_id):
    failure = item.get("failure") or {}
    if failure:
        if failure.get("type") == "usageLimitExceeded":
            raise CodexImageError("Your ChatGPT Codex image usage limit was reached.")
        raise CodexImageError("Codex could not generate that image.")
    path = item.get("savedPath")
    if not isinstance(path, str) or not re.fullmatch(r"[a-f0-9-]{36}", thread_id):
        raise CodexImageError("Codex did not return an image file.")
    source = Path(path)
    scoped_dir = output_root / thread_id
    if source.is_symlink() or not source.resolve().is_relative_to(scoped_dir):
        raise CodexImageError("Codex returned an unexpected image location.")
    with source.open("rb") as stream:
        data = stream.read(MAX_IMAGE + 1)
    if len(data) > MAX_IMAGE:
        raise CodexImageError("The generated image exceeds Wordperch’s size limit.")
    return image_media(data), data
