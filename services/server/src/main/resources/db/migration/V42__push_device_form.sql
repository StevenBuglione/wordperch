-- Which kinds of news alert, and quiet hours, follow the reader's account now, not each device. A device says what
-- it is, so news routed to phones only reaches phones.
ALTER TABLE push_device ADD COLUMN form TEXT NOT NULL DEFAULT 'phone' CHECK (form IN ('phone', 'tablet', 'computer'));
ALTER TABLE push_device DROP COLUMN kinds;
ALTER TABLE push_device DROP COLUMN quiet;
