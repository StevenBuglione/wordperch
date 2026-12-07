import json
import io
import hashlib
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from uuid import uuid4
from dictations import Dictations, MIN_CLIP_BYTES
from voice import spoken_text
from notebook import AssistantError, assistant_options, Vault, assistant, chapter_quiz, quiz_excerpt


class ChapterQuiz(unittest.TestCase):
    def test_prepares_three_grounded_questions_with_one_provider_call(self):
        excerpts = ["The lighthouse keeper counted seven fishing boats before dusk.",
                    "The harbor captain crossed the mouth of the river at noon.",
                    "The last ferry carried three heavy crates to the northern island."]
        generated = [{"question": "How many boats were counted?", "correct": "seven", "distractor": "eight"},
                     {"question": "When did the captain cross?", "correct": "at noon", "distractor": "at dusk"},
                     {"question": "Where did the ferry deliver its cargo?", "correct": "the northern island", "distractor": "the mainland"}]
        response = {"choices": [{"message": {"content": json.dumps({"questions": generated})}}]}
        settings = {"WORDPERCH_AI_ADAPTER": "openai", "WORDPERCH_AI_URL": "http://localhost/reader",
                    "WORDPERCH_AI_MODEL": "default-test", "WORDPERCH_AI_MODELS": "batch-test"}
        with patch.dict(os.environ, settings), patch("notebook.profiles", return_value={}), \
             patch("notebook.request.urlopen", return_value=io.BytesIO(json.dumps(response).encode())) as send:
            questions = chapter_quiz(excerpts, model="batch-test", difficulty="easy")["questions"]
        send.assert_called_once()
        prompt = json.loads(send.call_args.args[0].data)
        self.assertEqual(prompt["model"], "batch-test")
        self.assertEqual(json.loads(prompt["messages"][1]["content"])["passages"], excerpts)
        self.assertEqual([item["evidence"] for item in questions], excerpts)
        self.assertEqual([item["choices"][item["answer"]] for item in questions], [item["correct"] for item in generated])

    def test_chapter_recap_resolves_the_model_citation_against_the_requested_chapter(self):
        source = "The ferry waited at the pier.\n\n[…]\n\nThe keeper arrived with a lamp."
        thought = json.dumps({"latest":"Recap chapter three", "about":{"title":"Harbor Lights","chapter":"Chapter 3","scope":"chapter"},
                              "screen":"Chapter 4"})
        generated = {"reply":"The keeper brought a lamp to the ferry.","sourceId":2}
        settings = {"WORDPERCH_AI_ADAPTER":"ollama","WORDPERCH_AI_URL":"http://localhost/api/chat"}
        response = {"message":{"content":json.dumps(generated)}}
        with patch.dict(os.environ,settings), patch("notebook.profiles",return_value={}), \
             patch("notebook.request.urlopen",return_value=io.BytesIO(json.dumps(response).encode())) as send:
            recap = assistant("reading-review",source,thought)
        send.assert_called_once()
        self.assertEqual(recap["heading"],"Chapter 3 recap")
        self.assertEqual(recap["evidence"],"The keeper arrived with a lamp.")
        self.assertNotIn("Chapter 4",send.call_args.args[0].data.decode())


class VaultRoundTrip(unittest.TestCase):
    def test_edit_rename_retry_conflict_and_delete(self):
        with tempfile.TemporaryDirectory() as temp:
            vault = Vault(Path(temp)/"Vault", Path(temp)/"gateway.sqlite")
            note = dict(id=str(uuid4()), operation=str(uuid4()), title="The Quiet Coast", chapter="The Harbour",
                        edition="test-edition", position=32, quote="The gulls followed it inland.", created=1,
                        text="I noticed the birds.", revision="")
            status, first = vault.save(note)
            self.assertEqual(status, 200)
            old = next(vault.root.rglob("*.md"))
            renamed = old.with_name("A thought about birds.md")
            old.rename(renamed)
            renamed.write_text(renamed.read_text().replace("I noticed the birds.", "The birds follow the last boat.").replace("---\n", "---\ntags: [reading]\n", 1))
            edited, = vault.list()
            self.assertNotEqual(edited["revision"], first["revision"])
            self.assertEqual(vault.save(note), (200, edited))
            offline = dict(note, operation=str(uuid4()), revision=first["revision"], text="Offline phone edit")
            self.assertEqual(vault.save(offline), (409, {"current": edited}))
            saved = vault.save({**offline, "revision":edited["revision"]})
            self.assertEqual(saved[0], 200)
            self.assertIn("tags: [reading]", renamed.read_text())
            self.assertEqual(len(vault.list()), 1)
            renamed.unlink()
            self.assertEqual(vault.list(), [])
            self.assertEqual(vault.save(note), (409, {"deleted":True}))
            self.assertEqual(vault.save({**offline,"operation":str(uuid4())}), (409, {"deleted":True}))


class RecordingJobs(unittest.TestCase):
    def test_whisper_silence_marker_is_not_a_note(self):
        self.assertEqual(spoken_text(" [BLANK_AUDIO]\n[BLANK_AUDIO] "), "")
        self.assertEqual(spoken_text("[BLANK_AUDIO] Keep the [draft] here."), "Keep the [draft] here.")

    @patch("dictations.threading.Thread.start")
    def test_restarted_job_deduplicates_and_clears_audio(self, _thread):
        with tempfile.TemporaryDirectory() as temp:
            database = Path(temp) / "gateway.sqlite"
            vault = Vault(Path(temp) / "Vault", database)
            jobs = Dictations(database, vault, "whisper", "model")
            key = str(uuid4())
            note = dict(id=key, operation=str(uuid4()), edition="test", title="Harbour", chapter="One",
                        quote="The first boat was red.", created=1, position=0, revision="")
            meta = json.dumps(note).encode()
            payload = len(meta).to_bytes(4, "big") + meta + bytes(MIN_CLIP_BYTES)
            self.assertEqual(jobs.submit(key, payload), (202, {"status": "queued"}))
            restarted = Dictations(database, vault, "whisper", "model")
            with patch("dictations.transcribe", side_effect=OSError("interrupted")):
                self.assertTrue(restarted.process_next())
            with restarted.connect() as db:
                db.execute("UPDATE dictations SET after=0 WHERE id=?", (key,))
            with patch("dictations.transcribe", return_value="The boat was red.") as recognition:
                self.assertTrue(restarted.process_next())
                self.assertEqual(restarted.submit(key, payload), (202, {"status": "saved"}))
                self.assertFalse(restarted.process_next())
                recognition.assert_called_once()
            self.assertEqual([item["text"] for item in vault.list()], ["The boat was red."])
            with restarted.connect() as db:
                self.assertEqual(db.execute("SELECT pcm FROM dictations WHERE id=?", (key,)).fetchone(), (None,))


class GroundedQuestions(unittest.TestCase):
    def test_comparison_with_only_sections_uses_real_source_ids(self):
        source="Seven boats arrived. Two boats departed."
        generated={"reply":"", "heading":"Boat traffic", "sourceId":0, "next":"source", "sections":[
            {"label":"Arrival","body":"Seven arrived.","sourceId":1}, {"label":"Departure","body":"Two departed.","sourceId":2},
            {"label":"Invented","body":"A ferry sank.","sourceId":99}]}
        response=json.dumps({"message":{"content":json.dumps(generated)}}).encode()
        with patch.dict(os.environ,{"WORDPERCH_AI_ADAPTER":"ollama","WORDPERCH_AI_URL":"http://localhost/api/chat"}), patch("notebook.request.urlopen",return_value=io.BytesIO(response)):
            card=assistant("reading-ask",source,"Compare arrivals and departures.")
        self.assertEqual(card["reply"],"Seven arrived. Two departed.")
        self.assertEqual(card["evidence"],"Seven boats arrived.")
        self.assertEqual([s["evidence"] for s in card["sections"]],["Seven boats arrived.","Two boats departed."])

    def test_editor_keeps_dictated_claim_and_offers_only_grounded_corrections(self):
        source = "Seven boats returned to the harbor."
        raw = "um i think two boats returned"
        setting = {"WORDPERCH_AI_ADAPTER":"ollama", "WORDPERCH_AI_URL":"http://localhost/api/chat"}
        cases = [
            ({"body":source,"suggestion":"","citation":""}, raw, source),
            ({"body":"I think two boats returned.","suggestion":"They sank.","citation":"They sank."}, "I think two boats returned.", ""),
        ]
        for generated, body, suggestion in cases:
            response=json.dumps({"message":{"content":json.dumps(generated)}}).encode()
            with patch.dict(os.environ,setting), patch("notebook.request.urlopen",return_value=io.BytesIO(response)):
                edited=assistant("note-polish",source,raw)
            self.assertEqual(edited["body"],body)
            self.assertEqual(edited["suggestion"],suggestion)


    def test_reader_action_suggestions_require_an_explicit_request(self):
        setting = {"WORDPERCH_AI_ADAPTER":"ollama", "WORDPERCH_AI_URL":"http://localhost/api/chat"}
        generated = {"actions":[{"action":"go-to-chapter","value":"4"},{"action":"speed","value":"350"}]}
        body = json.dumps({"message":{"content":json.dumps(generated)}}).encode()
        with patch.dict(os.environ,setting), patch("notebook.request.urlopen",side_effect=[io.BytesIO(body) for _ in range(3)]):
            self.assertEqual(assistant("reader-action","Reading a book.","What did I just read?"),{"actions":[]})
            self.assertEqual(assistant("reader-action","Reading a book.","Run a shell command."),{"actions":[]})
            actual = assistant("reader-action","Reading a book.","Go to chapter four and slow down to 350 words per minute.")
            self.assertEqual(actual,generated)

    def test_reading_threads_require_grounded_evidence(self):
        source = "The keeper lit the lamp at dusk.\n\n[…]\n\nSeven boats came home."
        settings = {"WORDPERCH_AI_ADAPTER":"ollama", "WORDPERCH_AI_URL":"http://localhost/api/chat"}
        replies = [
            {"reply":"The keeper lit the lamp at dusk.", "evidence":"The keeper lit the lamp at dusk."},
            {"reply":"The invented detail.", "evidence":"The lighthouse keeper had a red dog."},
            {"reply":"I don't know.", "evidence":""},
            {"reply":"How many boats came home?", "evidence":"Seven boats came home."},
            {"reply":"Correct, seven boats came home.", "evidence":"Seven boats came home."},
        ]
        bodies = [io.BytesIO(json.dumps({"message":{"content":json.dumps(item)}}).encode()) for item in replies]
        with patch.dict(os.environ,settings), patch("notebook.request.urlopen",side_effect=bodies) as send:
            review = assistant("reading-review",source,"Review the chapter")
            self.assertIn(review["evidence"],source)
            with self.assertRaises(AssistantError):
                assistant("reading-review",source)
            unanswered = assistant("reading-ask",source,"What color was the dog?")
            self.assertEqual(unanswered["evidence"],"")
            question = assistant("reading-question",source,"Quiz me",difficulty="hard")
            self.assertEqual(question["reply"],replies[3]["reply"])
            grade = assistant("reading-grade",source,json.dumps({"latest":"Seven","question":question["reply"]}))
            self.assertEqual(grade["evidence"],"Seven boats came home.")
            prompt = json.loads(send.call_args.args[0].data)["messages"][1]["content"]
            self.assertIn(question["reply"],prompt)

    def test_evidence_is_pinned_before_model_generation(self):
        source = "The pilot tightened the anchor’s chain. The crew counted five boats before dawn."
        generated = {"question": "What did the pilot tighten?", "correct": "anchor’s chain",
                     "distractor": "A mooring rope", "evidence": "The pilot tightened the anchor's chain."}
        body = json.dumps({"message": {"content": json.dumps(generated)}}).encode()
        with patch.dict(os.environ, {"WORDPERCH_AI_ADAPTER": "ollama", "WORDPERCH_AI_URL": "http://localhost/api/chat"}), \
             patch("notebook.request.urlopen", return_value=io.BytesIO(body)):
            q = assistant("quiz", source)
        self.assertEqual(q["evidence"], "The pilot tightened the anchor’s chain.")
        self.assertEqual(q["choices"][q["answer"]], "anchor’s chain")
        self.assertIn(quiz_excerpt(source, "One?\nTwo?"), source)

    def test_configured_catalog_routes_model_and_hard_inference(self):
        source = "A storm cut power on the island. The keeper lit oil lamps to guide ships to shore."
        generated = {"question": "How did the keeper work around the outage?",
                     "correct": "Used light that did not rely on electricity",
                     "distractor": "Used the island's electric searchlights"}
        body = json.dumps({"message": {"content": json.dumps(generated)}}).encode()
        settings = {"WORDPERCH_AI_ADAPTER": "ollama", "WORDPERCH_AI_URL": "http://localhost/api/chat",
                    "WORDPERCH_AI_MODEL": "default-test", "WORDPERCH_AI_MODELS": "fast-test, deep-test, fast-test"}
        answer = "B" if hashlib.sha256(source.encode()).digest()[0] % 2 else "A"
        checked = {"message": {"content": json.dumps({"choice": answer})}}
        responses = [io.BytesIO(body), io.BytesIO(json.dumps(checked).encode())]
        with patch.dict(os.environ, settings), patch("notebook.request.urlopen", side_effect=responses) as send:
            self.assertEqual(assistant_options()["models"], ["default-test", "fast-test", "deep-test"])
            q = assistant("quiz", source, model="deep-test", difficulty="hard")
            sent = json.loads(send.call_args_list[0].args[0].data)
            self.assertEqual(sent["model"], "deep-test")
            self.assertIn("inference", sent["messages"][0]["content"])
            self.assertEqual(q["evidence"], source)
            self.assertEqual(q["choices"][q["answer"]], generated["correct"])
            with self.assertRaises(AssistantError):
                assistant("quiz", source, model="unconfigured")
            self.assertEqual(send.call_count, 2)
            with self.assertRaises(ValueError):
                assistant("quiz", source, difficulty="expert")

    def test_harness_receives_difficulty_and_discussion_uses_selected_model(self):
        source = "The lighthouse keeper counted seven boats at dusk."
        settings = {"WORDPERCH_AI_ADAPTER": "http", "WORDPERCH_AI_URL": "http://localhost/reader",
                    "WORDPERCH_AI_MODEL": "short", "WORDPERCH_AI_MODELS": "long"}
        result = {"question": "What did the keeper count?", "choices": ["Boats", "Lamps"],
                  "answer": 0, "evidence": source}
        with patch.dict(os.environ, settings), patch("notebook.request.urlopen", return_value=io.BytesIO(json.dumps(result).encode())) as send:
            assistant("quiz", source, model="long", difficulty="easy")
            self.assertEqual(json.loads(send.call_args.args[0].data)["difficulty"], "easy")
            send.return_value = io.BytesIO(b'{"reply":"Think about why the ships were there."}')
            assistant("discuss", source, "My thought", model="long")
            self.assertEqual(json.loads(send.call_args.args[0].data)["model"], "long")

    def test_duplicate_model_choices_recover_to_a_verifiable_gap(self):
        source = "The reader tied the last boat to the pier as darkness fell."
        generated = {"question": "Which boat?", "correct": "last boat", "distractor": "last boat"}
        body = json.dumps({"message": {"content": json.dumps(generated)}}).encode()
        with patch.dict(os.environ, {"WORDPERCH_AI_ADAPTER": "ollama", "WORDPERCH_AI_URL": "http://localhost/api/chat"}), \
             patch("notebook.request.urlopen", return_value=io.BytesIO(body)):
            q = assistant("quiz", source)
        self.assertEqual(q["kind"], "passage-recall")
        self.assertNotEqual(*q["choices"])
        self.assertIn(q["question"].removeprefix("Fill the gap: ").replace("____", q["choices"][q["answer"]]), source)


if __name__ == "__main__":
    unittest.main()
