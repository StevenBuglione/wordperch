"""Text-only adapters for administrator-configured AI CLI profiles."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import select
import signal
import subprocess
import tempfile
import threading
import time

PROVIDERS = ("codex", "claude", "copilot", "agy")
LABELS = {"codex": "Codex", "claude": "Claude", "copilot": "Copilot", "agy": "Antigravity"}
MODEL_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._:/+@ \[\]-]{0,149}\Z")
AGY_DENY = {f"{action}(*)" for action in (
    "read_file", "write_file", "command", "unsandboxed", "read_url", "execute_url", "download_url", "mcp",
)}
PROVIDER_ENV = {
    "codex": ("OPENAI_API_KEY", "CODEX_API_KEY"),
    "claude": ("ANTHROPIC_API_KEY", "ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX"),
    "copilot": ("COPILOT_GITHUB_TOKEN", "GH_TOKEN", "GITHUB_TOKEN"),
    "agy": ("GEMINI_API_KEY", "GOOGLE_APPLICATION_CREDENTIALS", "GOOGLE_CLOUD_PROJECT", "GOOGLE_CLOUD_LOCATION"),
}
MAX_OUTPUT = 256_000
CATALOG_LOCK = threading.Lock()
CATALOG = {}
RUN_SLOTS = threading.BoundedSemaphore(2)


class CliError(Exception):
    pass


def cli_id(provider, model):
    return f"cli:{provider}:{model}"


def is_cli_id(model):
    return isinstance(model, str) and model.startswith("cli:")


def model_ids(values):
    return tuple(dict.fromkeys(value for value in values if isinstance(value, str) and MODEL_ID.fullmatch(value)))


def profiles():
    try:
        settings = json.loads(os.environ.get("WORDPERCH_AI_CLI_PROFILES", "{}"))
        if not isinstance(settings, dict):
            return {}
        return {provider: entry for provider, entry in settings.items() if provider in PROVIDERS and isinstance(entry, dict)
                and all(isinstance(entry.get(key), str) and Path(entry[key]).is_absolute() for key in ("executable", "home"))
                and Path(entry["home"]).is_dir() and os.access(entry["executable"], os.X_OK)}
    except (OSError, ValueError):
        return {}


def process_env(provider, home):
    inherited = ("PATH", "LANG", "LC_ALL", "SSL_CERT_FILE", "SSL_CERT_DIR", "NODE_EXTRA_CA_CERTS", *PROVIDER_ENV[provider])
    env = {key: os.environ[key] for key in inherited if key in os.environ}
    node = Path(os.environ.get("WORDPERCH_AI_NODE", "node"))
    if node.is_absolute():
        env["PATH"] = str(node.parent) + os.pathsep + env.get("PATH",os.defpath)
    env.update(HOME=str(home), XDG_CONFIG_HOME=str(home / ".config"), XDG_DATA_HOME=str(home / ".local/share"),
               XDG_CACHE_HOME=str(home / ".cache"), XDG_STATE_HOME=str(home / ".local/state"),
               CODEX_HOME=str(home / ".codex"), CLAUDE_CONFIG_DIR=str(home / ".claude"),
               COPILOT_HOME=str(home / ".copilot"), NO_COLOR="1", TERM="dumb", GIT_CONFIG_NOSYSTEM="1")
    return env


@contextmanager
def launch(args, work, env, stdin=subprocess.PIPE, stderr=subprocess.DEVNULL):
    with subprocess.Popen(args, stdin=stdin, stdout=subprocess.PIPE, stderr=stderr,
                          cwd=work, env=env, start_new_session=True) as process:
        try:
            yield process
        finally:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass


def provider_failure(output):
    if re.search(r"weekly limit|out of usage credits|rate.limit|quota exceeded",output,re.I):
        reset = re.search(r"resets ([A-Za-z]{3} \d{1,2}, \d{1,2}(?::\d{2})?(?:am|pm) \(UTC\))",output,re.I)
        detail = f" It resets {reset[1]}." if reset else ""
        return CliError("This provider has reached its usage limit." + detail)
    if re.search(r"not authenticated|authentication required|not logged in",output,re.I):
        return CliError("This provider needs a sign-in on the Wordperch gateway.")
    return CliError("The CLI could not complete the request. Check its sign-in and model access on the gateway.")


def run(args, work, env, timeout, prompt=""):
    with tempfile.TemporaryFile() as input_file:
        input_file.write(prompt.encode())
        input_file.seek(0)
        with launch(args,work,env,stdin=input_file,stderr=subprocess.PIPE) as process:
            output, errors = bytearray(), bytearray()
            sources = {process.stdout:output, process.stderr:errors}
            deadline = time.monotonic() + timeout
            while sources:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise CliError("The model took too long to respond.")
                ready = select.select(sources,[],[],remaining)[0]
                if not ready:
                    raise CliError("The model took too long to respond.")
                for stream in ready:
                    block = os.read(stream.fileno(),8192)
                    if not block:
                        del sources[stream]
                    elif stream == process.stderr:
                        errors.extend(block[:max(0, 32_000-len(errors))])
                    else:
                        output.extend(block)
                        if len(output) > MAX_OUTPUT:
                            raise CliError("The model response was too large.")
            decoded = output.decode("utf-8",errors="replace")
            if process.wait(timeout=max(0.1,deadline-time.monotonic())) != 0:
                raise provider_failure(decoded + errors.decode("utf-8",errors="replace"))
            return decoded


def codex_models(executable, work, env):
    deadline = time.monotonic() + 8
    results = []
    with launch([executable, "app-server"], work, env) as process:
        fd = process.stdout.fileno()
        buffer = bytearray()

        def send(message):
            process.stdin.write((json.dumps(message) + "\n").encode())
            process.stdin.flush()

        def receive(message_id):
            while time.monotonic() < deadline:
                while b"\n" in buffer:
                    line, _, remainder = buffer.partition(b"\n")
                    buffer[:] = remainder
                    reply = json.loads(line)
                    if reply.get("id") == message_id and ("result" in reply or "error" in reply):
                        return reply["result"]
                if not select.select([fd], [], [], max(0, deadline-time.monotonic()))[0]:
                    break
                block = os.read(fd,8192)
                if not block or len(buffer) + len(block) > MAX_OUTPUT:
                    break
                buffer.extend(block)
            raise CliError("Unable to list Codex models.")

        send({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "wordperch", "version": "1.0"}}})
        receive(1)
        send({"method": "initialized"})
        cursor = None
        for number in range(2, 12):
            send({"id": number, "method": "model/list", "params": {"cursor": cursor, "limit": 100}})
            page = receive(number)
            results.extend(model.get("model") for model in page["data"]
                           if "text" in model.get("inputModalities", ["text"]))
            cursor = page.get("nextCursor")
            if not cursor:
                break
    return model_ids(results)


def discover(provider, entry):
    executable = entry["executable"]
    env = process_env(provider, Path(entry["home"]))
    with tempfile.TemporaryDirectory(prefix="wordperch-ai-") as work:
        if provider == "codex":
            return codex_models(executable, work, env)
        if provider == "agy":
            text = run([executable, "models"], work, env, 8)
            return model_ids(re.findall(r"^\s*([A-Za-z0-9][A-Za-z0-9._:-]*)(?: {2,}|\t+)\S",text,re.M))
        script = Path(__file__).with_name("cli-models.mjs")
        node = os.environ.get("WORDPERCH_AI_NODE", "node")
        return model_ids(json.loads(run([node, str(script), provider, executable], work, env, 8)))


def profile_catalog(provider, entry):
    manual = entry.get("models")
    if isinstance(manual, list):
        return model_ids(manual)
    key = (provider,entry["executable"],entry["home"])
    with CATALOG_LOCK:
        saved = CATALOG.get(key)
        if saved and saved[0] > time.monotonic():
            return saved[1]
    try:
        models = discover(provider, entry)
    except (CliError, OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError):
        models = saved[1] if saved else ()
        retry_after = 30
    else:
        retry_after = 300
    with CATALOG_LOCK:
        CATALOG[key] = (time.monotonic() + retry_after, models)
    return models


def cli_catalog(config):
    if not config:
        return {}
    with ThreadPoolExecutor(max_workers=len(config)) as pool:
        results = pool.map(lambda provider: profile_catalog(provider, config[provider]), config)
        return {cli_id(provider, model): (provider, model) for provider, models in zip(config, results)
                for model in model_ids(["default", *models])}


def cli_args(provider, model, executable, home):
    selection = ["--model", model] if model != "default" else []
    if provider == "codex":
        return [executable, "-a", "never", "--disable", "shell_tool", "-c", 'web_search="disabled"',
                "exec", "--sandbox", "read-only", "--ignore-user-config", "--ignore-rules", "--ephemeral",
                "--skip-git-repo-check", "--color", "never", *selection, "-"]
    if provider == "claude":
        return [executable, "-p", "--output-format", "json", "--tools", "", "--strict-mcp-config", "--mcp-config",
                '{"mcpServers":{}}', "--setting-sources", "", "--no-chrome", "--no-session-persistence",
                "--permission-prompts", "none", "--disable-slash-commands", "--max-turns", "1", *selection]
    if provider == "copilot":
        script = Path(__file__).with_name("cli-models.mjs")
        node = os.environ.get("WORDPERCH_AI_NODE", "node")
        return [node, str(script), provider, executable, model]
    settings_path = Path(home) / ".gemini/antigravity-cli/settings.json"
    try:
        settings = json.loads(settings_path.read_text())
        denied = settings["permissions"]["deny"]
        if not isinstance(denied,list) or not AGY_DENY.issubset(denied):
            raise ValueError
    except (OSError, KeyError, TypeError, ValueError) as exc:
        raise CliError("Configure the Antigravity profile's tool restrictions on the gateway.") from exc
    return [executable, "--mode", "plan", "--disable-slash-commands", "--input-format", "stream-json",
            "--output-format", "stream-json", *selection]


def json_answer(text):
    text = text.strip()
    match = re.fullmatch(r"```(?:json)?\s*([\s\S]*?)\s*```", text, re.I)
    value = json.loads(match[1] if match else text)
    if not isinstance(value, dict):
        raise ValueError("Expected a JSON object")
    return value


def cli_inference(provider, model, entry, prompt, timeout):
    home = Path(entry["home"])
    if not RUN_SLOTS.acquire(blocking=False):
        raise CliError("Both AI runners are busy. Try again in a moment.")
    try:
        with tempfile.TemporaryDirectory(prefix="wordperch-ai-") as work:
            args = cli_args(provider, model, entry["executable"], home)
            if provider == "agy":
                prompt = json.dumps({"event":"user","message":{"content":prompt}}) + "\n"
            text = run(args, work, process_env(provider, home), timeout, prompt)
        if provider in ("claude", "agy"):
            if provider == "agy":
                events = [json.loads(line) for line in text.splitlines() if line.strip()]
                envelope = next((event["result"] for event in reversed(events) if event.get("event") == "result"), {})
            else:
                envelope = json_answer(text)
            if envelope.get("is_error") or envelope.get("status") == "ERROR":
                raise provider_failure(text)
            text = envelope.get("result") or envelope.get("response") or envelope.get("text") or envelope.get("output")
            if not isinstance(text,str):
                raise ValueError("CLI response was missing text")
        return json_answer(text)
    except (OSError, subprocess.SubprocessError) as exc:
        raise CliError(f"{LABELS[provider]} is unavailable on the Wordperch gateway.") from exc
    finally:
        RUN_SLOTS.release()
