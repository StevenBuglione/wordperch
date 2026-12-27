-- Whether this person lets this TV use their own AI account. They choose on their phone when they say yes to the TV, and
-- later on the TV's page there. TVs that joined before this keep what they could do.
ALTER TABLE display_device ADD COLUMN own_ai INTEGER NOT NULL DEFAULT 1 CHECK (own_ai IN (0, 1, 2));
