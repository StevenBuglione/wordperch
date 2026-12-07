import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from ai_cli import AGY_DENY, CliError, cli_args, cli_inference, codex_models, discover, process_env, provider_failure
from notebook import AssistantError, assistant, assistant_options


class CLIProviders(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.binary = self.root / "installed-cli"
        self.binary.write_text(f"#!{sys.executable}\n")
        self.binary.chmod(0o700)
        self.settings = {name: {"home": directory.name, "executable": str(self.binary), "models": ["example-model"]}
                         for name in ("codex", "claude", "copilot", "agy")}
        patcher = patch.dict(os.environ, {"WORDPERCH_AI_CLI_PROFILES": json.dumps(self.settings)}, clear=True)
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_catalog_and_exact_provider_routing(self):
        options = assistant_options()
        self.assertTrue(options["enabled"])
        self.assertEqual(options["defaultModel"], "cli:codex:default")
        self.assertEqual(len(options["models"]), 8)
        source = "The ship waited for the harbor pilot before entering the channel."
        for provider in self.settings:
            with self.subTest(provider=provider), patch("notebook.cli_inference", return_value={"reply": "Example response"}) as invoke:
                result = assistant("discuss", source, "Why wait?", "cli:" + provider + ":example-model")
                self.assertEqual(result["reply"], "Example response")
                name, model, profile, prompt, timeout = invoke.call_args.args
                self.assertEqual((name, model), (provider, "example-model"))
                self.assertIn(source, prompt)
                self.assertIn("Do not use tools", prompt)
                self.assertEqual(profile, self.settings[provider])
        with self.assertRaises(AssistantError):
            assistant("discuss", source, "", "cli:claude:unavailable")

    def test_discovery_and_cli_prompt_roundtrip(self):
        self.binary.write_text(f"#!{sys.executable}\n" + '''import json,sys
if "app-server" in sys.argv:
    for line in sys.stdin:
        request=json.loads(line)
        if request.get("id") == 1:
            print(json.dumps({"id":1,"result":{}}),flush=True)
        elif request["method"] == "model/list":
            print(json.dumps({"id":request["id"],"result":{"data":[{"model":"mock-model","inputModalities":["text"]}]}}),flush=True)
else:
    prompt=sys.stdin.read()
    assert prompt == "example passage"
    assert prompt not in sys.argv
    assert "--disable" in sys.argv
    assert "--model" in sys.argv and sys.argv[sys.argv.index("--model")+1]=="mock-model"
    print(json.dumps({"reply":"OK"}))
''')
        profile = self.settings["codex"]
        self.assertEqual(codex_models(str(self.binary),self.root,process_env("codex",self.root)),("mock-model",))
        self.assertEqual(cli_inference("codex","mock-model",profile,"example passage",3),{"reply":"OK"})

    def test_antigravity_discovers_tab_delimited_model_ids(self):
        with patch("ai_cli.run", return_value="Fetching available models...\ngemini-4-neon-high\tGemini 4 Neon (High)\n"):
            self.assertEqual(discover("agy", self.settings["agy"]), ("gemini-4-neon-high",))

    def test_quota_error_excludes_raw_provider_output(self):
        failure = provider_failure("You've hit your weekly limit · resets Dec 9, 1am (UTC) · unexpected diagnostic")
        self.assertEqual(str(failure), "This provider has reached its usage limit. It resets Dec 9, 1am (UTC).")

    def test_agy_requires_tool_restrictions(self):
        with self.assertRaises(CliError):
            cli_args("agy","default",str(self.binary),self.root)
        path = self.root / ".gemini/antigravity-cli"
        path.mkdir(parents=True)
        (path / "settings.json").write_text(json.dumps({"permissions":{"deny":sorted(AGY_DENY)}}))
        self.binary.write_text(f"#!{sys.executable}\n" + '''import json,sys
assert "--mode" in sys.argv and sys.argv[sys.argv.index("--mode")+1]=="plan"
request=json.loads(sys.stdin.readline())
assert request["message"]["content"]=="example passage"
print(json.dumps({"event":"result","result":{"status":"SUCCESS","response":"{\\"reply\\":\\"OK\\"}"}}))
''')
        self.assertEqual(cli_inference("agy","default",self.settings["agy"],"example passage",3),{"reply":"OK"})


if __name__ == "__main__":
    unittest.main()
