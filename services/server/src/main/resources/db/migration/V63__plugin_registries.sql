-- Plugin registries the owner trusts (#95): a static JSON index at an HTTPS address, and the ed25519 public keys whose
-- signatures the server accepts for packages listed there. Removing a registry keeps what was installed from it.
CREATE TABLE plugin_registry (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    url TEXT NOT NULL UNIQUE,
    added_at INTEGER NOT NULL
) STRICT;

CREATE TABLE plugin_registry_key (
    registry_id TEXT NOT NULL REFERENCES plugin_registry(id) ON DELETE CASCADE,
    key_id TEXT NOT NULL,
    public_key BLOB NOT NULL CHECK (length(public_key) = 32),
    added_at INTEGER NOT NULL,
    PRIMARY KEY (registry_id, key_id)
) STRICT;

-- Where each plugin installed from a registry came from, and what the owner approved for it. A plugin with a row here
-- serves a reader only after that reader turns it on. The row goes when the plugin is uninstalled.
CREATE TABLE plugin_registry_install (
    plugin_id TEXT PRIMARY KEY,
    registry_id TEXT NOT NULL,
    registry_url TEXT NOT NULL,
    version TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    key_id TEXT NOT NULL,
    publisher TEXT NOT NULL,
    permissions_json TEXT NOT NULL,
    approved_at INTEGER NOT NULL
) STRICT;

-- Each reader's own choice to use an approved registry plugin. Kept when the plugin is uninstalled, unless the owner
-- deletes its data, so a reinstall comes back the way each reader left it.
CREATE TABLE plugin_reader_choice (
    principal_id TEXT NOT NULL REFERENCES library_reader(id),
    plugin_id TEXT NOT NULL,
    turned_on_at INTEGER NOT NULL,
    PRIMARY KEY (principal_id, plugin_id)
) STRICT;
