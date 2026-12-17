//! SQLite storage: the connection pool, transactions, the Flyway-compatible migration runner, backups and the schema lock.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;
