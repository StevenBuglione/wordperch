-- Who stopped an AI task (#211): reader or owner. Null for a task that wasn't stopped.
ALTER TABLE ai_task ADD COLUMN stopped_by TEXT;
