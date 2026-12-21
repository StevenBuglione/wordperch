This guide is for the coding agent building this plugin. Follow it from top to bottom. The folder you are in is a Rust
crate on the `__sdk__` SDK. It builds into a WebAssembly component for plugin API 2, and as generated its tests pass and
its package passes the check:

```bash
tools/dev/cargo test --manifest-path plugins/Cargo.toml --package __name__
```

Run that after every change. When it fails, the message says what to change.
