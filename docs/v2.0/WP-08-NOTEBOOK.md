# WP-08 saved study questions

In the web reader, generate a **Study question**, reveal its source passage if desired, and choose **Save study note**. **Study notes** in the same book opens the saved questions and exact quotes. Notes keep the original edition, resource and UTF-16 offsets. A saved note survives expiry of the generation job and can be listed without a configured provider. Saving the same job returns the same note.

The stock Kavita and Ollama fixture verified one grounded note, repeat save, independent reader denial and the saved quote offsets. The JVM fixture verified that cancelled work cannot create a note. The reader must retain edition access to view its notes through this surface.

Use **Add a reflection** under a saved question to save the reader’s own interpretation. The question and verified source stay attached. **Revision history** can restore an earlier reflection by writing a new revision. If the note changed in a second session, reload the latest revision and review it alongside the retained draft before saving. Download a Markdown copy with the note ID and revision in its frontmatter.

The stock Kavita and pinned Ollama run checked duplicate writes, stale revisions, changed operation replays, cross-reader denial, revision restore and the downloaded Markdown. Vault synchronization, general dictation and native conversation paths remain part of WP-08.
