-- A row here makes its reader an Admin: the same person and the same account, who may also open administration. There can
-- be several. The one admin an earlier version kept stays the admin, and the devices they trust stay trusted.
DROP TRIGGER admin_trust_ends_with_the_link;
CREATE TABLE admin_account_next (
    principal_id TEXT PRIMARY KEY NOT NULL REFERENCES library_reader(id) ON DELETE CASCADE,
    linked_at INTEGER NOT NULL
) STRICT;
INSERT INTO admin_account_next(principal_id, linked_at) SELECT principal_id, linked_at FROM admin_account;
DROP TABLE admin_account;
ALTER TABLE admin_account_next RENAME TO admin_account;

-- Only the trust of the person who stops being an admin ends. Another admin's devices are theirs.
CREATE TRIGGER admin_trust_ends_with_the_role AFTER DELETE ON admin_account BEGIN
    DELETE FROM admin_trusted_device
        WHERE verifier IN (SELECT verifier FROM reader_session WHERE reader_id = OLD.principal_id);
    DELETE FROM admin_approval
        WHERE verifier IN (SELECT verifier FROM reader_session WHERE reader_id = OLD.principal_id);
END;

-- While administration was open, a plugin kept that person's own data under "owner" instead of under their id. The one
-- admin gets a copy of it unless the plugin already keeps something of theirs. The first rows stay where they are.
INSERT INTO plugin_storage(plugin_id, key, value, updated_at)
    SELECT kept.plugin_id, 'reader/' || a.principal_id || '/' || substr(kept.key, length('reader/owner/') + 1),
           kept.value, kept.updated_at
    FROM plugin_storage kept JOIN admin_account a
    WHERE substr(kept.key, 1, length('reader/owner/')) = 'reader/owner/'
      AND (SELECT count(*) FROM admin_account) = 1
      AND NOT EXISTS (
          SELECT 1 FROM plugin_storage own
          WHERE own.plugin_id = kept.plugin_id
            AND substr(own.key, 1, length('reader/' || a.principal_id || '/')) = 'reader/' || a.principal_id || '/');
