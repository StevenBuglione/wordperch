-- Folders the owner lets a plugin read, and the small entries a plugin keeps in order (#113, #337).
--
-- plugin_folder is the owner's choice: directory is a folder inside the shared folder, and '' is all of it. asked_at
-- moves on when the owner asks for another look. The rest is what the plugin last reported.
CREATE TABLE plugin_folder (
    id TEXT PRIMARY KEY,
    plugin_id TEXT NOT NULL,
    directory TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    asked_at INTEGER NOT NULL,
    looked_at INTEGER,
    ready INTEGER NOT NULL DEFAULT 0,
    waiting INTEGER NOT NULL DEFAULT 0,
    unreadable INTEGER NOT NULL DEFAULT 0,
    problem TEXT,
    UNIQUE (plugin_id, directory)
);

CREATE TABLE plugin_record (
    plugin_id TEXT NOT NULL,
    list TEXT NOT NULL,
    id TEXT NOT NULL,
    position TEXT NOT NULL,
    words TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (plugin_id, list, id)
);
CREATE INDEX plugin_record_position ON plugin_record(plugin_id, list, position, id);

-- Music from the owner's own folders is now the plugin 'wordperch-music-files'. An installation that has a music folder
-- keeps the folder, who may listen and what every reader chose. 'plugins.adopt.' asks the next start to take the plugin
-- from the shelf, once.
INSERT INTO server_setting(name, value)
    SELECT 'plugins.adopt.wordperch-music-files', 'waiting' WHERE EXISTS (SELECT 1 FROM music_folder);

INSERT INTO plugin_folder(id, plugin_id, directory, added_at, asked_at)
    SELECT id, 'wordperch-music-files', directory, added_at, added_at FROM music_folder;

-- The plugin knows each folder already, so one taken away before its first look is forgotten too.
INSERT INTO plugin_storage(plugin_id, key, value, updated_at)
    SELECT 'wordperch-music-files', 'folder/' || id, '{}', added_at FROM music_folder;

-- The plugin's own lists: a track or playlist keeps its id, and its file is read once more.
INSERT INTO plugin_record(plugin_id, list, id, position, words, value)
    SELECT 'wordperch-music-files', 'files', id, folder_id || '/' || path, '', 'new' || char(10) || stamp FROM music_track;
INSERT INTO plugin_record(plugin_id, list, id, position, words, value)
    SELECT 'wordperch-music-files', 'files', id, folder_id || '/' || path, '', 'new' || char(10) || stamp FROM music_playlist;
INSERT INTO plugin_record(plugin_id, list, id, position, words, value)
    SELECT plugin_id, 'waiting', id, position, '', value FROM plugin_record WHERE list = 'files';

UPDATE music_access SET source = 'wordperch-music-files' WHERE source = 'server';
UPDATE reader_music SET source = 'wordperch-music-files' WHERE source = 'server';

-- The old tables stay for a server that goes back to an older version. Their rows stay until the plugin has read every
-- folder, so a failure before that loses nothing.
CREATE TRIGGER music_files_moved AFTER UPDATE OF looked_at ON plugin_folder
WHEN NEW.plugin_id = 'wordperch-music-files' AND EXISTS (SELECT 1 FROM music_folder) AND NOT EXISTS (
    SELECT 1 FROM plugin_folder WHERE plugin_id = 'wordperch-music-files'
        AND (looked_at IS NULL OR waiting > 0 OR problem IS NOT NULL))
BEGIN
    DELETE FROM music_folder;
END;
