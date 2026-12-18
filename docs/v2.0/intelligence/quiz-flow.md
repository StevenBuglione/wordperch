# Tap-first quizzes

[Implementation](implementation.md#using-explain-recap-and-quiz) · [Study quality bar](qualification.md#study-quality-bar) · [Tap-first quiz checks](qualification.md#tap-first-quiz)

**Decision record · December 14, 2026 · [#112](https://github.com/StevenBuglione/wordperch/issues/112).** Under the owner's delegation, the parent session set the design: one question per screen, answers as large tap targets, immediate feedback with a short explanation and its source passage, a progress bar, a calm look, Reduce Motion respected, full remote support, and typing only as an option. This record answers the issue's research questions for the first deliverable and lists what comes later.

## Decision

1. **Every quiz question can be answered by tapping.** The reader never has to type. Multiple choice, missing word, true or false, who said it and reading order are answered with taps or the remote's select button. Questions graded against the reader's own memory (recall, cause and motivation) show the answer on request, and the reader grades themselves with **Got it** or **Review**. **Type an answer** is an optional mode on phones, tablets and the web. TV doesn't offer it.
2. **Missing-word questions use a word bank.** When the passage gives at least two other words to choose from, the server asks **Which word belongs here?** with the choices as tiles. The typed missing-word question is kept only when there aren't enough choices, and it still works without typing.
3. **One question per screen, with feedback in place.** After an answer, the choices stay where they were, locked. The right answer is marked with a check, and a wrong choice with a cross. Below them, **Correct** or **Not quite** is announced to screen readers, followed by the short explanation, the quoted source passage, **Read passage** and **Make flashcard**. **Continue** moves on and takes TV focus. Nothing is shown in colour alone.
4. **The same quality bar applies.** Every question still comes from the existing OpenUI study program and passes the [study quality bar](qualification.md#study-quality-bar) before it is shown. A round that fails shows the original passages instead.
5. **Calm, not cartoonish.** The look uses the reader's own colours, type and cover. A segmented bar shows progress. There is no mascot, confetti, sound or streak in this deliverable. The only movement is the existing short fade between questions, and Reduce Motion turns it off.

## Research questions

**Which question types help retention, and how to mix them.** Retrieval practice with feedback helps retention more than re-reading, and recognition (choosing) is easier than recall (producing). For fiction, WordPerch mixes recognition questions about wording, speakers and order with recall questions about why something happened. The existing ranking keeps this mix: it prefers a skill the reader missed last time and avoids repeating a passage or type. Non-fiction needs definition and claim questions, which the text generator doesn't make yet. *Alternatives:* a fixed order of types (predictable but dull), or AI-only questions (fails when no model is connected).

**How reliably the model produces structured questions.** In the current design the model writes only the recall, cause and motivation questions, as OpenUI lines. Choice, missing word, true or false, who said it and order questions are built from the passage text, so they need no model. Every AI question must pass the #64 checks, including Answerable. Unreliable output is dropped line by line, and a page that still fails falls back to the passages. *Alternative:* let the model write every type. Rejected for now, because a wrong distractor or a second valid answer is hard to detect.

**How question types map to OpenUI and the existing data.** Each type is a `Challenge` with a `kind`, options, correct indices, a source and a short explanation. These are already validated as OpenUI study components (`QUIZ_TYPES` in [`study/mod.rs`](../../../crates/wordperch-domain/src/intelligence/study/mod.rs)). This deliverable changes no wire format, so earlier clients keep working, and existing rounds resume unchanged. Plugin question types wait for the declarative catalog in #107.

**Gamification without nagging.** This deliverable has none: the score, the recent rounds and **Worth another look** are enough. If added later, a streak or daily goal must be off by default, quiet during quiet hours, and never shown on TV without the reader's choice. Missed questions can already become flashcards on the existing review schedule.

**Accessibility of tiles and ordering.** Ordering uses taps, not dragging: tap passages in order, and tap a numbered one again to take it out. This works with TalkBack, VoiceOver, Switch Access and the D-pad. Each tile states its position and whether it is selected, correct or the reader's wrong choice. Screen reader and Switch Access checks on hardware remain open.

## First deliverable

**Acceptance criteria**

- Every question type in a round can be answered without typing, on phone, tablet, web and TV.
- A missing-word question offers a word bank when the passage gives two or more other words.
- After an answer, the choices stay visible and locked. The right answer has a check, and a wrong pick a cross and a label. Below them come **Correct** or **Not quite**, the explanation, the quoted passage, **Read passage** and **Continue**.
- True or false shows two large side-by-side tiles. Ordering shows each pick's position and offers **Clear**.
- Typing appears only after **Type an answer**, and never on TV.
- TV focus lands on the first choice, then on **Continue** after an answer. Reduce Motion removes the fade.
- Quiz pages still pass the study quality bar, and the replay scorecard stays at "enable".

**Verification:** `tools/dev/rust-gate check` runs the server's study tests ([`study.rs`](../../../crates/wordperch-intelligence/tests/study.rs)) and the study quality checks. `tools/dev/flutter-review check` runs the Flutter study tests, including [`study_interaction_test.dart`](../../../apps/flutter/test/study_interaction_test.dart) and [`study_test.dart`](../../../apps/flutter/test/study_test.dart). Use synthetic text only.

## Later

- Match pairs as two columns of tiles, and **find it in the passage** by tapping a sentence.
- Haptics and an optional end-of-round sound that follow system settings.
- An optional streak and daily goal, off by default.
- Non-fiction question types.
- Question types from plugins through #107.
- Hardware checks with TalkBack, VoiceOver and Switch Access.
