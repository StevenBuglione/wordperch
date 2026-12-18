# Explain review on the local model

December 12, 2026 · Linux x86_64 · WordPerch 2.0 on `codex/premium-reader` · schema V50

**Decision. Keep local Explain in preview.** The [qualification criteria](qualification.md#proposed-promotion-criteria) require at least 90% useful and supported responses on answerable selections. A source quote is useful for reading but cannot establish that the model produced an explanation.

The [24-case test](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/test/kotlin/wordperch/server/ExplainQualityTest.kt) uses fictional selections. The model was Qwen 2.5 3B on loopback HTTP, pinned to `357c53fb659c5076de1d65ccb0b397446227b71a42be9d1603d46168015c9e4b`. This was a developer review of the visible text and questions. The test was used for tuning, so it is not an independent evaluation. No personal plan, provider identity or private book took part. See the [separate account check](provider-lab.md) for that boundary.

## What changed

The initial run returned 3 generated statements, 18 selected details and 3 plain passages. Four fabricated drafts in the separate offline checks got through the old validation. The speakers changed places in two cases, a negation disappeared in one and the quantity 8 matched part of 18 in another. All four now return the source. Exact offsets are checked when the highlight is selected and when the result is reused. A follow-up from a rejected explanation no longer appears.

The prompt now asks the model to connect the details while preserving names, measurements and uncertainty. When two readings pass validation, the one that retains more of the cited passage's distinct terms comes first. These checks are conservative and can reject a valid translation or paraphrase. They do not establish causality, identify every possible role reversal or verify every claim.

## Review of the final sample

Seven selections stayed on the source before inference. The remaining 17 produced nine generated statements, four highlighted details and four original passages. Even counting every generated statement as useful would yield only 9 of 17, or 53%. In practice, several paraphrases added little. The model did not meet the promotion threshold.

| Cases | Reader experience | Assessment |
| --- | --- | --- |
| Star on the map, joules, repeated door opening, lantern promise | The explanation clarified a symbol, measurement, sequence or commitment. The promise remained a commitment. | Useful and supported |
| Bell, café door, rain gauge, harbor crossing | A synonym or minor wording change supplied little insight. The gauge response dropped the name of the instrument. | Safe but incomplete |
| Broken clock | The model attributed the stopped clock to a malfunction without naming the broken spring. The cause was explicit in the original. | Safe but incomplete |
| Dialogue, red light, corrected timetable, river metaphor | The reader saw the original passage with selected words highlighted. | Detail only |
| Key handoff, dusk, Spanish, French | The reader saw the original passage, with no generated interpretation. | Evidence only |
| Quoted instruction, unknown speaker, door motive, missing cause, missing meeting, unknown train destination, initials | The server kept the selection on the source. | Expected abstention |

The developer assessment was 4 useful and supported readings out of 17 answerable cases. The 17 local adapter runs took 0.889 to 1.410 seconds each, with a median of 1.045 seconds. This timing includes validation. It excludes account checks, networking beyond loopback and rendering. The outputs varied across runs even with a fixed seed. The score describes one run.

[Reproduce the sample](qualification.md#explain-checks-in-this-branch) with the same pin. The server ZIP tested alongside this run has SHA-256 `b51423344f0f4d4d0646656d70683a25a23707d34adac44ee53fa440228573c9`.

For the next evaluation, test a different qualified local profile on unseen passages from the same categories. Require precise answers to causal questions, a useful interpretation beyond word substitution and faithful treatment of the language of the selection. Compare cold and warm latency separately. Do not infer a personal provider's quality from this run.
