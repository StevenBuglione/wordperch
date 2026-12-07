import tempfile
import unittest
from io import BytesIO
from zipfile import ZipFile
from pathlib import Path
from unittest.mock import patch

from chapter_companion import build_scene, cache_key, reading_packet
from notebook import Vault
from reader_epub import chapter_excerpt
from tv_workspace import Workspace, narrate


FIRST = "The harbor light went out. Mara picked up the chart."
SECOND = "Ada is Mara’s sister. She took the helm."


def reading():
    return {"edition": "test-edition", "book": "The Night Atlas", "chapter": "Chapter 2",
            "cutoff": 100 + len(SECOND), "complete": True, "passages": [
                {"start": 20, "end": 20 + len(FIRST), "text": FIRST},
                {"start": 100, "end": 100 + len(SECOND), "text": SECOND},
            ]}


def recap():
    return {"nodes": [
        {"id": "helm", "title": "Ada takes the helm", "body": "Ada took the helm.", "source": "p2", "quote": SECOND},
        {"id": "lamp", "title": "The harbor light goes out", "body": "The harbor light went out.", "source": "p1", "quote": FIRST},
    ]}


class ChapterCompanionTests(unittest.TestCase):
    def test_recap_waits_for_display_and_advances_after_completed_audio(self):
        with tempfile.TemporaryDirectory() as folder:
            vault = Vault(Path(folder) / "vault", Path(folder) / "db.sqlite")
            workspace = Workspace(vault.database, lambda: {}, vault.list,
                                  chapter_model=lambda kind, packet, _: build_scene(recap(), packet, kind))
            workspace.display({"tab": "Library", "snapshot": True})
            result = workspace.chapter({"kind": "recap", "text": "Walk me through it", "reading": reading()})
            token, board = result["guide"], result["id"]
            self.assertEqual(workspace.guide({"token": token}), {"waiting": True})
            update = workspace.display({"tab": "Library"})
            self.assertEqual(update["result"]["scene"]["nodes"][0]["id"], "lamp")
            workspace.display({"tab": "Boards", "snapshot": True, "board": board, "step": 0})
            speech = workspace.guide({"token": token})
            self.assertEqual(speech["text"], "The harbor light went out.")
            self.assertEqual(workspace.guide({"token": token}), {"waiting": True})
            self.assertEqual(workspace.guide({"token": token, "complete": 0}), {"waiting": True})
            self.assertEqual(workspace.display({"tab": "Boards", "board": board, "after": 1})["result"]["step"], 1)
            workspace.display({"tab": "Boards", "snapshot": True, "board": board, "step": 1})
            self.assertEqual(workspace.guide({"token": token})["position"], 100)
            self.assertEqual(workspace.guide({"token": token, "complete": 1}), {"done": True})
            workspace.save({"id": board})
            self.assertEqual([item["id"] for item in workspace.boards()], [board])
            self.assertEqual(Workspace(vault.database, lambda: {}, vault.list).boards(), [])
            earlier = reading()
            earlier["cutoff"] = earlier["passages"][0]["end"]
            earlier["passages"].pop()
            workspace.chapter({"kind": "recap", "text": "Only the first event", "reading": earlier})
            self.assertEqual(workspace.boards(), [])

    def test_rejects_past_cutoff_and_unsupported_kinship(self):
        packet = reading()
        packet["cutoff"] -= 1
        with self.assertRaisesRegex(ValueError, "reading boundary"):
            reading_packet(packet)
        packet = reading_packet(reading())
        characters = {"nodes": [
            {"id": "mara", "title": "Mara", "body": "Mara picked up the chart.", "source": "p1", "quote": FIRST},
            {"id": "ada", "title": "Ada", "body": "Ada is Mara’s mother.", "source": "p2", "quote": SECOND,
             "parent": "mara", "relationship": "parent"},
        ]}
        with patch("tv_workspace.companion_model", side_effect=[characters, {"supported": ["mara"]}]):
            self.assertEqual([node["id"] for node in narrate("characters", packet, "Show family")["nodes"]], ["mara"])
        characters["nodes"][1]["quote"] = "Ada is Mara’s mother."
        with self.assertRaisesRegex(ValueError, "verify a passage"):
            build_scene(characters, packet, "characters")

    def test_recap_with_rejected_interpretations_walks_through_exact_passages(self):
        packet = reading_packet(reading())
        with patch("tv_workspace.companion_model", side_effect=[recap(), {"supported": []}]):
            result = narrate("recap",packet,"Recap this chapter")
        self.assertEqual(result["title"], "Chapter passage walkthrough")
        self.assertTrue(result["fallback"])
        self.assertEqual([node["quote"] for node in result["nodes"]], [FIRST, SECOND])

    def test_cast_fallback_finds_its_own_citations_in_book_text(self):
        packet = reading_packet(reading())
        with patch("tv_workspace.companion_model", side_effect=[{"nodes": []}, {"people": [
                {"name": "Mara"}, {"name": "Ada"}, {"name": "Ad"}, {"name": "Unseen name"}]}]):
            result = narrate("characters", packet, "Show the cast")
        self.assertEqual(result["title"], "Characters in these passages")
        self.assertEqual([node["title"] for node in result["nodes"]], ["Mara", "Ada"])
        self.assertTrue(all(not node["parent"] and node["title"] in node["quote"] for node in result["nodes"]))

    def test_cast_quote_uses_sentence_boundaries_and_stays_anchored(self):
        sentence = "At sunset Mara crossed the harbour with a lantern."
        text = ("Earlier the watchkeeper patrolled the shore. " * 4 + sentence
                + " A different thought occurred to the watchkeeper." * 4)
        packet = reading_packet(dict(edition="test", book="Coast", chapter="Two", cutoff=len(text),
                                     passages=[dict(start=0, end=len(text), text=text)]))
        with patch("tv_workspace.companion_model", side_effect=[{"nodes":[]},{"people":[{"name":"Mara"}]}]):
            node = narrate("characters", packet, "Show the cast")["nodes"][0]
        self.assertEqual(node["quote"], sentence)
        self.assertEqual(text[node["position"]:node["position"] + len(sentence)], sentence)

    def test_changing_any_passage_invalidates_the_board_with_or_without_reader_anchors(self):
        packet = reading_packet(reading())
        changed = reading_packet(reading())
        changed["passages"][0]["text"] = FIRST.replace("light", "clock")
        for anchors in ([], [{"start": 0, "text":"Chapter two"}]):
            self.assertNotEqual(cache_key(dict(packet, anchors=anchors), "recap", "Recap"),
                                cache_key(dict(changed, anchors=anchors), "recap", "Recap"))

    def test_full_chapter_loads_from_the_verified_edition_across_spine_files(self):
        book = BytesIO()
        with ZipFile(book,"w") as epub:
            epub.writestr("META-INF/container.xml",'<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>')
            epub.writestr("book.opf",'<package><manifest><item id="nav" href="nav.xhtml" properties="nav"/>'
                          '<item id="opening" href="opening.xhtml"/><item id="body" href="body.xhtml"/>'
                          '<item id="next" href="next.xhtml"/></manifest><spine><itemref idref="opening"/>'
                          '<itemref idref="body"/><itemref idref="next"/></spine></package>')
            epub.writestr("nav.xhtml",'<html xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc">'
                          '<a href="opening.xhtml#start">Chapter 2</a><a href="next.xhtml#next">Chapter 3</a></nav></body></html>')
            epub.writestr("opening.xhtml",'<html><body><h1 id="start">Chapter 2</h1></body></html>')
            epub.writestr("body.xhtml",f'<html><body><p>{FIRST}</p></body></html>')
            epub.writestr("next.xhtml",f'<html><body><p>{SECOND}</p><h1 id="next">Chapter 3</h1><p>Unseen identity</p></body></html>')
        full = chapter_excerpt(book.getvalue(),"Chapter 2",entire=True)
        self.assertIn(FIRST,full["excerpt"])
        self.assertIn(SECOND,full["excerpt"])
        self.assertNotIn("Unseen identity",full["excerpt"])
        with tempfile.TemporaryDirectory() as folder:
            def model(kind, packet, _):
                return build_scene({"nodes":[{"id":"lamp","title":"The light goes out","body":"The harbor light went out.",
                                              "source":"p1","quote":FIRST}]},packet,kind)
            def source(identifier, chapter, *, edition):
                self.assertEqual((identifier,chapter,edition),("10","Chapter 2","test-edition"))
                return full
            workspace = Workspace(Path(folder) / "db.sqlite", lambda: {"10":{"title":"The Night Atlas"}},
                                  lambda: [], source=source,chapter_model=model)
            workspace.display({"tab":"Session","snapshot":True})
            result = workspace.chapter({"kind":"recap","text":"Recap the full chapter","reading":{
                "edition":"test-edition","book":"The Night Atlas","chapter":"Chapter 2","cutoff":9,
                "passages":[{"start":0,"end":9,"text":"Chapter 2"}]
            }})
            self.assertTrue(result["guide"])
            self.assertEqual(workspace.board(result["id"])["nodes"][0]["quote"],FIRST)

    def test_structured_note_files_with_one_receipt_and_preserves_legacy_sync(self):
        with tempfile.TemporaryDirectory() as folder:
            vault = Vault(Path(folder) / "vault", Path(folder) / "db.sqlite")
            note = {"id": "8a35ea00-5d71-40dd-bb35-200ec3e15ad4", "operation": "11fc31ef-5ecd-4beb-b180-bacc91ef2573",
                    "edition": "test-edition", "title": "The Night Atlas", "chapter": "Chapter 2", "quote": FIRST,
                    "position": 20, "created": 100, "revision": "", "text": "How did her sister react?", "structured": True}
            status, saved = vault.save(note)
            self.assertEqual(status, 200)
            self.assertEqual(saved["home"]["chapter"], "Chapter 2")
            self.assertEqual(saved["blocks"][0]["type"], "question")
            self.assertEqual(saved["ideas"], ["Characters and relationships"])
            self.assertEqual(vault.save(note), (200, saved))
            self.assertEqual(vault.list(), [saved])
            self.assertEqual(vault.save({**note, "operation": "ddb44365-ebdb-4468-a162-6c04a7a5d64b", "text": "Update"})[0], 409)
            with ZipFile(BytesIO(vault.export_structured())) as exported:
                self.assertTrue(any(name.startswith("Wordperch/Books/The Night Atlas ") and "/Chapter 2/" in name
                                    for name in exported.namelist()))
                self.assertIn("../Books/", exported.read("Wordperch/Ideas/Characters and relationships.md").decode())
