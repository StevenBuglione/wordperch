-- The digest WordPerch vouched for when the owner approved a plugin: one shipped with a release or signed with WordPerch's
-- own key (#309). Null for any other plugin, which runs only while the owner allows developer plugins.
ALTER TABLE plugin_installation ADD COLUMN reviewed_sha256 TEXT;

-- A server that already runs plugins keeps running them: the setting starts on there, and Admin says why.
INSERT INTO server_setting(name, value)
    SELECT 'plugins.developer', 'kept' WHERE EXISTS (SELECT 1 FROM plugin_installation WHERE enabled = 1);
