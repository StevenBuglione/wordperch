"""No credentials, network, provider calls, microphone or audio permissions."""
from pathlib import Path
import queue
import runpy
from unittest.mock import Mock, patch
import unittest

lab = runpy.run_path(str(Path(__file__).with_name("codex_voice_lab.py")))


class OfflineRecovery(unittest.TestCase):
    def test_injected_failures_and_automated_undo_are_offline_only(self):
        for mode, options in [
            ("mic", dict(recovery=True)),
            ("mic", dict(withdraw=True)),
            ("sample", dict(withdraw=True)),
            ("offline", dict(withdraw=True, recovery=True)),
            ("sample", dict(recovery=True, lost_undo=True)),
            ("offline", dict(recovery=True, interactive=True)),
            ("offline", dict(lost_undo=True)),
            ("offline", dict(recovery=True, interrupt=True)),
        ]:
            with self.subTest(mode=mode, options=options):
                with self.assertRaisesRegex(RuntimeError, "isolated peer|recovery fixture"):
                    lab["run"](mode, None, **options)


class VoiceAccounts(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict(lab["Client"].login.__globals__, {"report": Mock()}))
        self.client = client = object.__new__(lab["Client"])
        client.p = Mock()
        client.login_id = None
        client.login_requested = client.login_completed = client.logged_in = client.active = False
        client.backlog = []
        client.events = queue.Queue()
        client.account = Mock(return_value=None)
        client.call = Mock()
        self.start = {"type":"chatgpt", "loginId":"fake", "authUrl":"https://auth.openai.com/"}

    def test_managed_login_and_sign_out_never_open_a_thread(self):
        self.client.events.put({"method":"account/login/completed",
                                "params":{"loginId":"other", "success":True}})
        self.client.events.put({"method":"account/login/completed",
                                "params":{"loginId":"fake", "success":True}})
        self.client.call.side_effect = [self.start, {}]
        self.client.account.side_effect = [{"type":"chatgpt"}, None]
        with patch("subprocess.Popen") as opener:
            self.client.login(lambda: False)
        self.assertTrue(self.client.logged_in)
        self.assertEqual(self.client.call.call_args.args, ("account/login/start",
                         {"type":"chatgpt", "useHostedLoginSuccessPage":True}))
        self.assertEqual(opener.call_args.args[0], ["xdg-open", self.start["authUrl"]])
        self.client.close()
        self.assertEqual([c.args[0] for c in self.client.call.call_args_list],
                         ["account/login/start", "account/logout"])
        self.assertEqual(self.client.account.call_count, 2)
        with self.assertRaisesRegex(RuntimeError, "No managed account"):
            self.client.start("fake", lambda: False)

    def test_account_mismatch_cannot_begin_a_session(self):
        self.client.events.put({"method":"account/login/completed",
                                "params":{"loginId":"fake", "success":True}})
        self.client.call.side_effect = [self.start, {}]
        self.client.account.side_effect = [{"type":"apiKey"}, None]
        with patch("subprocess.Popen"), self.assertRaisesRegex(RuntimeError, "ChatGPT account required"):
            self.client.login(lambda: False)
        with self.assertRaisesRegex(RuntimeError, "No managed account"):
            self.client.start("fake", lambda: False)
        self.client.close()
        self.assertEqual([c.args[0] for c in self.client.call.call_args_list],
                         ["account/login/start", "account/logout"])

    def test_cancel_before_login_does_not_open_browser_or_start_request(self):
        with patch("subprocess.Popen") as opener, self.assertRaises(lab["VoiceStopped"]):
            self.client.login(lambda: True)
        opener.assert_not_called()
        self.client.call.assert_not_called()

    def test_cancel_before_browser_open_cancels_id_and_checks_logout(self):
        self.client.call.side_effect = [self.start, {"status":"canceled"}, {}]
        with patch("subprocess.Popen") as opener, self.assertRaises(lab["VoiceStopped"]):
            self.client.login(lambda: self.client.login_id is not None)
        opener.assert_not_called()
        self.client.close()
        self.assertEqual([c.args[0] for c in self.client.call.call_args_list],
                         ["account/login/start", "account/login/cancel", "account/logout"])
        self.client.account.assert_called_once()
        self.client.p.wait.assert_called_once()

    def test_cancel_wins_over_queued_login_success(self):
        self.client.call.side_effect = [self.start, {"status":"notFound"}, {}]
        self.client.backlog = [{"method":"account/login/completed",
                                "params":{"loginId":"fake", "success":True}}]
        with patch("subprocess.Popen") as opener, self.assertRaises(lab["VoiceStopped"]):
            self.client.login(lambda: opener.called)
        with self.assertRaisesRegex(RuntimeError, "cancellation unconfirmed"):
            self.client.close()
        self.assertFalse(self.client.logged_in)
        self.assertEqual(self.client.call.call_args.args[0], "account/logout")
        self.client.account.assert_called_once()
        self.client.p.wait.assert_called_once()

    def test_cancellation_interrupts_waiting_for_browser(self):
        self.client.events = Mock()
        self.client.events.get.side_effect = queue.Empty
        with self.assertRaises(lab["VoiceStopped"]):
            self.client.wait(lambda event: True, 280, lambda: self.client.events.get.called)
        self.client.events.get.assert_called_once_with(timeout=.2)

    def test_login_timeout_without_id_still_attempts_logout(self):
        self.client.call.side_effect = [RuntimeError("timeout"), {}]
        with self.assertRaisesRegex(RuntimeError, "timeout"):
            self.client.login(lambda: False)
        with self.assertRaisesRegex(RuntimeError, "cancellation unconfirmed"):
            self.client.close()
        self.assertEqual(self.client.call.call_args.args[0], "account/logout")
        self.client.account.assert_called_once()

    def test_logout_rejects_residual_identity_and_closes_process(self):
        self.client.login_requested = self.client.login_completed = self.client.logged_in = True
        self.client.account.return_value = {"type":"chatgpt"}
        with self.assertRaisesRegex(RuntimeError, "logout unconfirmed"):
            self.client.close()
        self.client.p.stdin.close.assert_called_once()
        self.client.p.wait.assert_called_once()

    def test_read_only_thread_usage_is_bound_to_the_stopped_turn(self):
        c = self.client
        c.thread_id = "synthetic-thread"
        c.logged_in = c.active = True
        c.stopped = False
        self.assertEqual("unknown", c.usage())
        c.call.assert_not_called()
        c.stopped = True
        for thread, value, expected in [
            ("synthetic-thread", 1, "1"), ("synthetic-thread", 1001000, "1001000"),
            ("other", 2000000, "unknown"), (None, 1, "unknown"),
            *(("synthetic-thread", v, "unknown") for v in [None, -1, 0, True, "13", 2**63, 1.5]),
        ]:
            c.call.reset_mock()
            c.call.return_value = {"summary":{"estimatedUsageCreditsMicros":20000000},
                                  "threadUsage":{"threadId": thread, "estimatedUsageCreditsMicros":value}}
            self.assertEqual(expected, c.usage())
            c.call.assert_called_once_with("account/usage/read", {"threadId":"synthetic-thread"}, 6)
        c.call.reset_mock()
        c.thread_id = None
        self.assertEqual("unknown", c.usage())
        c.call.assert_not_called()

    def test_usage_unavailable_still_logs_out_without_retry(self):
        c = self.client
        c.thread_id = "synthetic-thread"
        c.login_requested = c.login_completed = c.logged_in = c.active = True
        c.call.side_effect = [{}, RuntimeError("no estimate"), {}]
        c.close()
        self.assertEqual("unknown", c.estimate)
        self.assertTrue(c.stopped and c.logout_verified)
        self.assertEqual([call.args[0] for call in c.call.call_args_list],
                         ["thread/realtime/stop", "account/usage/read", "account/logout"])

    def test_unconfirmed_stop_does_not_imply_failed_logout_or_a_free_turn(self):
        c = self.client
        c.thread_id = "synthetic-thread"
        c.login_requested = c.login_completed = c.logged_in = c.active = True
        c.call.side_effect = [RuntimeError("unknown stop"), {}]
        with self.assertRaisesRegex(RuntimeError, "stop unconfirmed"):
            c.close()
        self.assertFalse(c.stopped)
        self.assertTrue(c.logout_verified)
        self.assertEqual([call.args[0] for call in c.call.call_args_list],
                         ["thread/realtime/stop", "account/logout"])

    def test_stop_after_thread_start_prevents_realtime_request(self):
        self.client.logged_in = True
        self.client.call.return_value = {"thread":{"id":"fake"}}
        with self.assertRaises(lab["VoiceStopped"]):
            self.client.start("fake", lambda: self.client.call.called)
        self.client.call.assert_called_once()
        self.assertEqual(self.client.call.call_args.args[0], "thread/start")
        self.assertFalse(self.client.active)


class VoiceBoundaries(unittest.TestCase):
    def test_voice_session_cannot_preannounce_a_write(self):
        options = lab["realtime_start"]("thread", "offer")
        self.assertEqual(options["transport"], {"type":"webrtc", "sdp":"offer"})
        self.assertEqual(options["version"], "v3")
        self.assertTrue(options["clientManagedHandoffs"])
        for name in ("includeStartupContext", "flushTranscriptTailOnSessionEnd",
                     "delegationAckFiller", "backendReasoningStatus"):
            self.assertIs(options[name], False)
        self.assertNotIn("initialItems", options)
        self.assertNotIn(lab["VERIFIED"], str(options))
        self.assertNotIn(lab["SAY"], str(options))

    def test_whole_utterance_only(self):
        for prompt in [lab["SAY"], "Please, add a book mark here!", "please add a bookmark here"]:
            self.assertTrue(lab["command"](prompt))
        for prompt in ["", "Please add", "Please don't add a bookmark here.",
                       "Do not " + lab["SAY"], lab["SAY"] + " Delete it.",
                       lab["SAY"] * 2, "Please add a bookmark here in my other book",
                       "Please send these notes.", "I already saved your bookmark."]:
            self.assertFalse(lab["command"](prompt))

    def test_speech_is_a_single_application_supplied_sentence(self):
        class Sender:
            thread_id = "isolated-test"
            calls = []
            def call(self, method, params):
                self.calls.append((method, params))
        sender = Sender()
        lab["Client"].speak(sender)
        self.assertEqual(sender.calls, [("thread/realtime/appendSpeech",
                          {"threadId": "isolated-test", "text": lab["VERIFIED"]})])


if __name__ == "__main__":
    unittest.main()
