-- Whether a date the server's admin added comes back every year, such as a birthday. The words may now be an empty list:
-- the date's name then says which books fit.
ALTER TABLE home_date ADD COLUMN yearly INTEGER NOT NULL DEFAULT 0 CHECK (yearly IN (0, 1));
