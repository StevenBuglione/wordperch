ALTER TABLE local_provider_grant ADD COLUMN can_schedule INTEGER NOT NULL DEFAULT 0 CHECK(can_schedule IN (0,1));

UPDATE study_prompt_job SET state='cancelled',fence=NULL,reason='study_schedule_grant_required'
WHERE scheduled_at IS NOT NULL AND state IN ('queued','running');
