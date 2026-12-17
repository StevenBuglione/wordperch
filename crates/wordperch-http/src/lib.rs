//! The axum adapter: routers per area, sign-in extractors, error mapping, rate limits, reader static files and streams. The only library crate that uses axum.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;
