# WP-08 saved study questions

In the web reader, generate a **Study question**, reveal its source passage if desired, and choose **Save study note**. **Study notes** in the same book opens the saved questions and exact quotes. Notes keep the original edition, resource and UTF-16 offsets. A saved note survives expiry of the generation job and can be listed without a configured provider. Saving the same job returns the same note.

The stock Kavita and Ollama fixture verified one grounded note, repeat save, independent reader denial and the saved quote offsets. The JVM fixture verified that cancelled work cannot create a note. The reader must retain edition access to view its notes through this surface.

Use **Add a reflection** under a saved question to save the reader’s own interpretation. The question and verified source stay attached. **Revision history** can restore an earlier reflection by writing a new revision. If the note changed in a second session, reload the latest revision and review it alongside the retained draft before saving. Download a Markdown copy with the note ID and revision in its frontmatter.

The stock Kavita and pinned Ollama run checked duplicate writes, stale revisions, changed operation replays, cross-reader denial, revision restore and the downloaded Markdown.

## Assistant turns, scoped TV presentation, Markdown vault sync, FTS5 search and dictation (A1–A5)

Schema migration `V28__assistant_vault_dictation.sql` adds durable assistant turns, single-display presentation state, owner-scoped Markdown vault sync tracking and conflict isolation, a SQLite FTS5 note search index (`note_search_fts`), retryable dictation intake, and device-bound audio tickets.

- **Server-owned assistant turns (`POST /api/v2/assistant/turns`, `AssistantTurns.kt`)**: Executes deterministic pace commands directly without inference, pins ambiguous multi-edition clarifications to `screenRevision` with finite expiry (rejecting stale ordinals and cross-reader claims, supporting clean cancellation), and answers passage lookups strictly within contiguous confirmed reading coverage (plus optional single-turn `temporaryChapterHref` that never alters `confirmed_reading_range` or the reader's bookmark).
- **Scoped TV presentation & audio tickets (`POST/DELETE /api/v2/displays/{id}/presentation`, `save-draft`, `undo`)**: Targets one explicitly selected display owned by the caller, records acknowledged display revisions, commits drafts idempotently with operation receipts, rejects stale undos (`409 study_note_changed`) without erasing independent edits, and binds one-time audio delivery tickets to `(principal, device, turn)`.
- **Markdown vault sync & FTS5 search (`VaultSyncAndSearch.kt`, `GET /api/v2/notes/search`)**: Exports notes atomically with `wordperch_id` and `wordperch_revision` frontmatter, detects renames by ID, isolates concurrent edits and duplicate IDs into `vault_sync_conflict` (writing versioned siblings instead of overwriting), treats unmounted vault folders as a safe no-op with zero deletions, and filters FTS5 note search by principal, edition ACL and confirmed spoiler scope.
- **Retryable dictation & retention (`DictationAndRetention.kt`)**: Stages bounded audio privately, rejects empty/decoder-marker transcripts, commits one durable study note per `(principal, operationId)` before deleting staged audio, returns the exact receipt on replay, and cleans up expired staging/tickets/clarifications via `cleanupExpiredRetention` without touching committed notes.

`AssistantNotebookTest`, `DisplayCinemaTest`, the Astryx web UI (`apps/web/assistant-notebook.tsx` + `apps/web/tv-cinema.tsx`), and live HTTP verification (`tests/integration/local_enrichment_batch.py`) verify scenarios A1–A5 end-to-end. Physical iPhone/G2/Sony hardware audio qualification (`A6`) remains tracked under physical device gates.
