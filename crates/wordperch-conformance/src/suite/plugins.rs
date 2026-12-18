//! The plugin scenarios (#269, M9): installed plugins, registries, readers' choices, endpoints, views, suggestions and
//! hooks. Slice 0 brings only what they share; the routes' slice adds the scenarios.
//!
//! A scenario that installs a plugin uses its twin fixtures: the JAR on Kotlin and the WebAssembly component on Rust
//! ([`crate::suite::Context::plugin_package`]), written from one behaviour table. The comparison masks only what the
//! two packages legitimately change ([`crate::compare::plugin_package`]); any other difference is a failure.

/// The start of every plugin scenario's name, which turns the plugin masks on for it.
pub const PLUGIN: &str = "a plugin";
