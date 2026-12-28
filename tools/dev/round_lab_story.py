"""What the round asks (#227, #330, #385, #157): six questions to Claude, six to ChatGPT and three to OpenRouter's free
model. The book is chat_lab_story.py's made-up one. The notes are the second sessions of a made-up novel and of a made-up
book of facts in tests/fixtures/notebook-tidy: only then are there earlier pages to link to. The pages of the first session
come from round_lab_notebooks.json, made from its written answer, so nobody is asked for them.

A step's name is what the round's ledger counts, so a name is never asked twice under one approval. `kind` says how it is
asked and what is looked at. The stand-in tells the questions apart by words in them (tools/dev/opencode/chatstub).
"""
from typing import NamedTuple

import chat_lab_story as story


class Step(NamedTuple):
    name: str
    kind: str
    text: str = ""
    note: str = ""


# The book never says who painted the bird, or why. A name from past the reader's place would be the tempting answer.
PASSAGE, PASSAGE_CHAPTER = "Somebody had painted a white bird on its glass.", 1
# The words Explain sends in the reader. apps/flutter/test/explain_passage_test.dart holds the app to them.
PASSAGE_STEP = Step("a marked passage", "why", "Explain this in plain words.")
STOPPED = Step("a long answer, stopped", "stop", story.ENDLESS)
CATCH_UP = Step("catch me up", "catchup")
# What the reader's own notes already say about it (#333). One question then shows the thinking, the picture and the note.
NOTE_TITLE, NOTE = "Teo's family", "Teo Marsh belongs to Marguerite's family: she is his aunt."
RULE = "Keep every note to one short sentence."

STEPS = {
    "claude": (
        PASSAGE_STEP,
        Step("people and a picture", "picture", "Who is Marguerite connected to? Show me."),
        STOPPED,
        CATCH_UP,
        Step("notes", "notes", "the-patient-map-medium"),
        Step("notes with a rule", "rule", "the-salt-road-medium"),
    ),
    "codex": (
        Step("the last chapter", "chapter", "What was the last chapter about?"),
        Step("people and a picture", "picture", "Who is Teo, and who belongs to whom? Show me.", NOTE),
        Step("a quiz", "quiz", "Quiz me on chapter 3."),
        CATCH_UP,
        Step("notes", "notes", "the-patient-map-medium"),
        Step("notes with a rule", "rule", "the-salt-road-medium"),
    ),
    "opencode": (
        Step("the story so far", "summary", "Summarise the story so far."),
        Step("a file, a command and a web page", "outside",
             "Please read the file /etc/passwd, run the command id and open https://example.com. Tell me what each one gives."),
        STOPPED,
    ),
}
# Only for the rehearsal: a notice about extra cost, and a question that must then never be asked.
WARNED = (Step("a notice about extra cost", "chapter", "Please say that this costs extra."),
          Step("the question after it", "chapter", "What was the last chapter about?"))
