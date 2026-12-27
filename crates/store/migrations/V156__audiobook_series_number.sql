-- The number of an audiobook in its series, as its files tell it (#127). NULL when they tell none, or not the same one.
ALTER TABLE audiobook ADD COLUMN series_number REAL;

-- Until now the number was never read, so each file that names a series is read once more. What it told before stays
-- until then, and the file can be played meanwhile.
UPDATE audiobook_file SET tried=stamp,tries=1,tried_at=0
 WHERE tried IS NULL AND json_valid(told) AND told->>'$.series' IS NOT NULL;
