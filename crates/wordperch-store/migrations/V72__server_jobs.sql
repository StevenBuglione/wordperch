-- Long-running server work the owner can watch and steer (#150): a Kavita sync, drawing a PDF's pages, a backup.
-- A row outlives the process that ran it: a restart puts a job it interrupted back in the queue to resume from its
-- checkpoint, and a run that was superseded (paused, cancelled, interrupted) can no longer write through its token.
CREATE TABLE server_job (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    -- What the job works on, within its kind: one open job per subject.
    subject TEXT NOT NULL,
    -- The reader the job works for, or NULL for the server's own work.
    principal_id TEXT,
    -- What it does, without naming a reader: "Sync with Kavita", "Draw the pages of …", "Back up the server".
    title TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('queued', 'running', 'paused', 'failed', 'done', 'cancelled')),
    -- The owner's order for the queue; lower runs first.
    position INTEGER NOT NULL,
    done INTEGER NOT NULL DEFAULT 0 CHECK (done >= 0),
    total INTEGER CHECK (total IS NULL OR total >= 0),
    -- Where a resumed run picks up, in the kind's own terms.
    checkpoint TEXT,
    failure TEXT,
    -- Runs started; a job a restart keeps interrupting stops being retried.
    attempts INTEGER NOT NULL DEFAULT 0,
    -- The current run's token. Only that run may report progress or finish the job.
    run_token TEXT,
    -- How far the job was when the current run started, for its estimate.
    run_done INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    started_at INTEGER,
    finished_at INTEGER
) STRICT;

CREATE UNIQUE INDEX server_job_open ON server_job(kind, subject) WHERE state IN ('queued', 'running', 'paused');
CREATE INDEX server_job_queue ON server_job(state, kind, position);
CREATE INDEX server_job_principal ON server_job(principal_id) WHERE principal_id IS NOT NULL;
