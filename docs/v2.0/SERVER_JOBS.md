# Server jobs

Long-running work on the server runs as jobs (#150). The owner watches and steers them in **Admin → Jobs**. A reader's device lists that reader's own jobs and the server's under **Settings → About → On your server**. That list is read-only, and on a TV it is the only list.

## Kinds

| Kind | What starts it | Pause | Resumes from |
| --- | --- | --- | --- |
| `catalog_sync`: Sync the library | A signed-in request when the reader's catalog is older than 15 minutes, as before | Yes | The series already read. A sync reads again only series Kavita says changed. |
| `pdf_pages`: Draw the pages of a PDF or comic | A reader opening a page that isn't drawn yet. It is queued at most once a day per book and width, so a job the owner cancelled doesn't come back on the next page turn. | Yes | The first page not yet kept in `staging/pages` |
| `backup`: Back up the server | **Back up now** in Admin → Jobs | No. It can be cancelled between steps. | The start. Half-written staging from an interrupted run is removed first. |

A backup writes the same verified snapshot as `wordperch backup create-with-originals`. It goes to a new `wordperch-<UTC time>` folder in `WORDPERCH_BACKUP_DIR`, which defaults to `<state>/backups`. Only the server's user can read that folder. A cancelled or interrupted backup leaves no folder behind. Copy finished backups off the machine as described in [operations](WP-10-OPERATIONS.md).

Another lane can add a kind (offline caching for #93, say) by adding a `Kind` to `KINDS` and `Registered::kind` in `crates/wordperch-jobs/src/kinds.rs`, and a runner that claims its jobs (`wordperch_jobs::claim`) and reports progress (`wordperch_jobs::report`). A run must leave finished work in place, so that the next run continues from it.

## States and controls

Each job is in one of these states: `queued`, `running`, `paused`, `failed`, `done` or `cancelled`. The owner can:

- pause a waiting job, or a running one whose kind allows it;
- resume a paused job, or try a failed one again;
- cancel any job that hasn't finished;
- move waiting jobs up or down the queue.

Each kind runs in its own lanes: Kavita syncs eight at once, the others one at a time. A failed job says what to do next. The text comes from its kind's `advice`, such as "Kavita refused this reader's key. They sign in with Kavita again in Settings…".

Progress is reported as `done` of `total`. The time left is estimated from the current run's pace. Finished and cancelled jobs are kept for a week, and failed ones for a month.

## Crash safety

Every row lives in `server_job`. Each run holds a random token, and only the run whose token the row still has can record progress or finish the job.

- **Pause or cancel:** clears the token, so a run that is still stopping can't write over the change.
- **Clean shutdown:** puts running jobs back in the queue without counting the run.
- **Start after a crash:** jobs a dead process left `running` go back in the queue and resume from their checkpoint. A job that has been interrupted five times fails with `interrupted_repeatedly` instead.
- **Restore:** a restored database starts with an empty queue.

A queued Kavita sync doesn't store the reader's key. After a restart or a resume, it asks the library for the key the same way a request from that reader would.

## Verification

- `JobsTest` covers:
  - queue order and one open job per subject;
  - pause, resume and cancel, including a kind that can't pause;
  - reordering;
  - failures with advice and trying again;
  - restart recovery and the attempt limit;
  - clean shutdown;
  - the reader's filtered list;
  - the time-left estimate;
  - the once-a-day window.
- `InterruptedJobTest` runs the library and queue in a child JVM. A database trigger halts that JVM in the middle of a Kavita sync, a PDF's pages and a backup. A fresh start on the same files must then finish each job: the sync finds the reader's key by itself, pages drawn before the kill aren't drawn again, and the backup leaves one verified folder and no staging.
- `JobTextTest` checks the wording of states, progress and controls.
- The Playground renders `jobs-admin` (phone, tablet and web) and `jobs-reader` (every device, TV included).
