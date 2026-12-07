# WP-10 database backup and restore

Run the installed WordPerch CLI with the same state and asset environment as the live service. Choose a writable parent and a new snapshot directory.

```sh
wordperch backup create /backups/wordperch-2026-12-07
wordperch backup verify /backups/wordperch-2026-12-07
wordperch backup restore /backups/wordperch-2026-12-07 /recovery/state
```

Create copies a consistent SQLite snapshot using the online backup API. The manifest records schema, byte size, SHA-256 digest and capture time. Verify checks the digest, schema and SQLite integrity and foreign keys. Restore requires a new destination, verifies again before publication and invalidates old browser and display sessions. Pending study jobs require review before resubmission. The source server and its newer writes remain available. Use the normal owner recovery command against the restored state.

Run `python3 tests/integration/database_backup.py` after building `:services:server:installDist`. The installed CLI retained a write before the backup boundary, excluded a later write and refused a corrupted or existing destination. The JVM fixture verified the restored installation needs a fresh owner session while the original session still works on the source.

This snapshot includes SQLite only. A complete restore also requires separate copies of the encryption key, original EPUB source and durable assets. Matched asset manifests, managed Kavita backup hooks, signing, retention, update automation and image rollback drills remain open. [SQLite online backup](https://sqlite.org/backup.html)
