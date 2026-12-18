-- A review belongs to one placed version of a reader's flashcard. No copied answers.
CREATE TABLE ai_card_review (
    id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
    principal_id TEXT NOT NULL,
    note_id TEXT NOT NULL UNIQUE REFERENCES reader_note(id) ON DELETE CASCADE,
    note_revision INTEGER NOT NULL,
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision >= 0),
    streak INTEGER NOT NULL DEFAULT 0 CHECK(streak BETWEEN 0 AND 5),
    due_at INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX card_review_due ON ai_card_review(principal_id, due_at);

CREATE TABLE ai_card_action (
    principal_id TEXT NOT NULL,
    operation_id TEXT NOT NULL,
    review_id TEXT NOT NULL REFERENCES ai_card_review(id) ON DELETE CASCADE,
    base_revision INTEGER NOT NULL,
    recalled INTEGER NOT NULL CHECK(recalled IN (0,1)),
    received_at INTEGER NOT NULL,
    PRIMARY KEY(principal_id, operation_id)
);
CREATE INDEX card_action_review ON ai_card_action(review_id);
CREATE INDEX card_action_age ON ai_card_action(principal_id, received_at);

-- The portable card form ends in a separate #flashcard paragraph.
CREATE VIEW reviewable_card AS
    SELECT principal_id, id, revision FROM reader_note
    WHERE placement IS NULL AND substr(body, -12) = char(10,10) || '#flashcard'
      AND instr(substr(body, 1, length(body)-12), char(10,10)) > 1
      AND trim(substr(body, instr(body, char(10,10))+2, length(body)-13-instr(body, char(10,10)))) <> '';
INSERT INTO ai_card_review(principal_id, note_id, note_revision)
    SELECT principal_id, id, revision FROM reviewable_card;

CREATE TRIGGER card_created AFTER INSERT ON reader_note BEGIN
    INSERT INTO ai_card_review(principal_id, note_id, note_revision)
        SELECT principal_id, id, revision FROM reviewable_card WHERE id=NEW.id;
END;
-- Edit, merge, undo, move or edition replacement all invalidate the old schedule.
CREATE TRIGGER card_changed AFTER UPDATE ON reader_note
WHEN OLD.revision IS NOT NEW.revision OR OLD.body IS NOT NEW.body OR OLD.placement IS NOT NEW.placement
  OR OLD.edition_id IS NOT NEW.edition_id OR OLD.principal_id IS NOT NEW.principal_id
BEGIN
    DELETE FROM ai_card_review WHERE note_id=OLD.id;
    INSERT INTO ai_card_review(principal_id, note_id, note_revision)
        SELECT principal_id, id, revision FROM reviewable_card WHERE id=NEW.id;
END;
