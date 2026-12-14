-- A reader's one-time consent to send passages through their own key to a remote provider (#17). Without a row
-- nothing is sent through that provider. Where the provider reports a cost per request, the row holds the spend
-- bounds the reader chose, in millionths of the currency like ai_operation.cost; elsewhere both are NULL.
-- Withdrawing deletes the row; the key itself stays in the vault until the reader removes it.
CREATE TABLE reader_spend_consent (
    principal_id TEXT NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (length(provider) BETWEEN 1 AND 64),
    per_task INTEGER CHECK (per_task IS NULL OR per_task > 0 AND per_task <= 1000000),
    daily INTEGER CHECK (daily IS NULL OR daily >= per_task AND daily <= 10000000),
    currency TEXT NOT NULL CHECK (currency = 'USD'),
    accepted_at INTEGER NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    CHECK ((per_task IS NULL) = (daily IS NULL)),
    PRIMARY KEY (principal_id, provider)
);

-- The most a request may cost, reserved before it is sent, in the consent's currency. A request whose cost isn't
-- confirmed counts toward the day's spend at this amount. NULL for routes without a spend consent.
ALTER TABLE ai_operation ADD COLUMN ceiling INTEGER CHECK (ceiling IS NULL OR ceiling > 0);
