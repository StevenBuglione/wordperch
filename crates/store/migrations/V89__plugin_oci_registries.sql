-- Plugin registries are OCI registries (#307): url holds a registry address such as ghcr.io/example/plugins, and keys are
-- cosign's P-256 points (65 bytes). Registries and 32-byte ed25519 keys added before this stay listed until the owner
-- removes them, but nothing installs from them.
CREATE TABLE plugin_registry_key_next (
    registry_id TEXT NOT NULL REFERENCES plugin_registry(id) ON DELETE CASCADE,
    key_id TEXT NOT NULL,
    public_key BLOB NOT NULL CHECK (length(public_key) IN (32, 65)),
    added_at INTEGER NOT NULL,
    PRIMARY KEY (registry_id, key_id)
) STRICT;
INSERT INTO plugin_registry_key_next SELECT registry_id, key_id, public_key, added_at FROM plugin_registry_key;
DROP TABLE plugin_registry_key;
ALTER TABLE plugin_registry_key_next RENAME TO plugin_registry_key;

-- The digest of the installed package's OCI manifest; null for one installed before this.
ALTER TABLE plugin_registry_install ADD COLUMN manifest_digest TEXT;
