ALTER TABLE study_prompt_job ADD COLUMN scheduled_at INTEGER;
CREATE INDEX study_prompt_due ON study_prompt_job(state,scheduled_at,created_at);
