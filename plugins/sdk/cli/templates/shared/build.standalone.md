1. **Test, build and check**: `wordperch-plugin test`. The package lands at `target/wordperch/__name__.wasm`. Tests run on
   the SDK's test host, which answers every call as the server does.
2. **Format and lint**: `cargo fmt` and `cargo clippy --all-targets -- -D warnings`. The lints in Cargo.toml are the ones
   WordPerch's own plugins keep.
3. Commit `Cargo.lock`, so everyone builds the same package.

The build needs Rust's `wasm32-unknown-unknown` target. rustup adds it from `rust-toolchain.toml`.
