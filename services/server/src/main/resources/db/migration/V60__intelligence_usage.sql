-- What each request cost and how sure WordPerch is of it (#52). Receipts still hold no question, passage or answer.
-- charge: none (this server or a practice sample), allowance (a plan's allowance), estimate (credits the provider
-- estimated), confirmed (usage the provider reported) or unknown. A missing cost is never read as free.
-- resolution: not_charged when the reader checked with the provider that an unknown request wasn't charged.
ALTER TABLE ai_operation ADD COLUMN provider TEXT;
ALTER TABLE ai_operation ADD COLUMN charge TEXT NOT NULL DEFAULT 'none'
    CHECK (charge IN ('none', 'allowance', 'estimate', 'confirmed', 'unknown'));
ALTER TABLE ai_operation ADD COLUMN input_units INTEGER;
ALTER TABLE ai_operation ADD COLUMN output_units INTEGER;
ALTER TABLE ai_operation ADD COLUMN cost INTEGER;
ALTER TABLE ai_operation ADD COLUMN currency TEXT;
ALTER TABLE ai_operation ADD COLUMN reference TEXT;
ALTER TABLE ai_operation ADD COLUMN reported_model TEXT;
ALTER TABLE ai_operation ADD COLUMN resolution TEXT CHECK (resolution IN ('not_charged'));
-- Requests through a ChatGPT plan used its allowance; until one settled, whether it did is unknown.
UPDATE ai_operation SET charge = CASE WHEN state IN ('completed', 'sources') THEN 'allowance' ELSE 'unknown' END
    WHERE destination = 'openai';

-- The owner's per-reader request limits, counted over the last 24 hours and the last 30 days. NULL means no limit.
ALTER TABLE reader_permission ADD COLUMN daily_requests INTEGER CHECK (daily_requests IS NULL OR daily_requests > 0);
ALTER TABLE reader_permission ADD COLUMN monthly_requests INTEGER CHECK (monthly_requests IS NULL OR monthly_requests > 0);
