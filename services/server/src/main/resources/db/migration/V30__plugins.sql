-- The owner's decisions about each installed plugin. The JAR itself lives in the plugins
-- directory; this row survives upgrades so a new version keeps its grants and settings.
CREATE TABLE plugin_installation (
    id TEXT PRIMARY KEY,
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    granted_json TEXT NOT NULL,
    settings_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

-- Each plugin's private key-value storage. Deleted with the plugin unless the owner keeps it.
CREATE TABLE plugin_storage (
    plugin_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (plugin_id, key)
) STRICT;
