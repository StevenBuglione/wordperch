# Server jobs

Long-running work on the server runs as jobs (#150). The owner watches and steers them in **Admin → Jobs**. A reader's device lists that reader's own jobs and the server's under **Settings → About → On your server**. That list is read-only, and on a TV it is the only list.

## Kinds

| Kind | What starts it | Pause | Resumes from |
| --- | --- | --- | --- |
| `catalog_sync`: Sync the library | A signed-in request when the reader's catalog is older than 15 minutes, as before | Yes | The series already read. A sync reads again only series Kavita says changed. |
| `pdf_pages`: Draw the pages of a PDF or comic | A reader opening a page that isn't drawn yet. It is queued at most once a day per book and width, so a job the owner cancelled doesn't come back on the next page turn. | Yes | The first page not yet kept in `staging/pages` |
| `cover_check`: Check the covers | The end of a library sync, or a change to the books in the server's own folders, when a cover hasn't been looked at yet | Yes | The covers not checked yet. A cover is looked at again only when the library says its book changed, its file changed or the rules did. |
| `backup`: Back up the server | **Back up now**, or the server itself between 2 and 6 a.m. when the last nightly backup is 20 hours old. A server that is off at night backs up once the last one is 36 hours old, whatever the time. One with no backup yet makes its first after an hour. A backup dated in the future, left by a clock that was wrong, doesn't count. | No. It can be cancelled between steps. | The start. Half-written staging from an interrupted run is removed first. |

A backup writes the same verified snapshot as `wordperch backup create-with-originals`. It goes to a new `wordperch-<UTC time>` folder in `WORDPERCH_BACKUP_DIR`, which defaults to `<state>/backups`. Only the server's user can read that folder. A cancelled or interrupted backup leaves no folder behind. Unchanged original books are hard links to the previous backup's copies, so another backup costs little more than the database. Copy finished backups off the machine as described in [operations](WP-10-OPERATIONS.md).

A nightly backup's folder ends in `-nightly`, and one made before a restore ends in `-before-restore`. After each backup the server keeps the newest seven nightly backups, one for each of the four weeks before those, and the newest three made before a restore. It never deletes a backup the owner started. `WORDPERCH_NIGHTLY_BACKUPS=off` stops the nightly ones.

Another lane can add a kind (offline caching for #93, say) by adding a `Kind` to `KINDS` and `Registered::kind` in `crates/jobs/src/kinds.rs`, and a runner that claims its jobs (`wordperch_jobs::claim`) and reports progress (`wordperch_jobs::report`). A run must leave finished work in place, so that the next run continues from it.

## States and controls

Each job is in one of these states: `queued`, `running`, `paused`, `failed`, `done` or `cancelled`. The owner can:

- pause a waiting job, or a running one whose kind allows it;
- resume a paused job, or try a failed one again;
- cancel any job that hasn't finished;
- move waiting jobs up or down the queue.

Each kind runs in its own lanes: Kavita syncs eight at once, the others one at a time. A failed job says what to do next. The text comes from its kind's `advice`, such as "Kavita refused this reader's key. They connect Kavita again in Settings…".

Progress is reported as `done` of `total`. The time left is estimated from the current run's pace. Finished and cancelled jobs are kept for a week, and failed ones for a month.

## Crash safety

Every row lives in `server_job`. Each run holds a random token, and only the run whose token the row still has can record progress or finish the job.

- **Pause or cancel:** clears the token, so a run that is still stopping can't write over the change.
- **Clean shutdown:** puts running jobs back in the queue without counting the run.
- **Start after a crash:** jobs a dead process left `running` go back in the queue and resume from their checkpoint. A job that has been interrupted five times fails with `interrupted_repeatedly` instead.
- **Restore:** a restored database starts with an empty queue.

A queued Kavita sync doesn't store the reader's key. After a restart or a resume, it asks the library for the key the same way a request from that reader would.

## Verification

- `crates/jobs/tests/queue.rs` runs the queue on the real schema. It covers:
  - reordering waiting jobs;
  - pausing and cancelling a run, which stops at its next report;
  - a backup that can't pause while it runs;
  - failures with advice, and a resume that starts the attempts again;
  - the reader's filtered list, without names or controls;
  - the time-left estimate;
  - keeping finished jobs a week and failures a month;
  - the backup job's verified snapshot;
  - restart recovery: a run a dead process left goes back in the queue with its checkpoint, and one that keeps dying fails.
- The conformance suite's jobs scenarios (`crates/conformance/src/suite/jobs.rs`) check over HTTP who may see and change jobs, the owner's controls, a reader's and their TV's own list, and a backup started from Admin → Jobs.
- `owner_test.dart` and `account_test.dart` cover the Admin → Jobs page and a reader's Background jobs.
