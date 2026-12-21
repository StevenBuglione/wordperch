1. **Test natively**: `tools/dev/cargo test --manifest-path plugins/Cargo.toml --package __name__`. The first run adds
   the crate to `plugins/Cargo.lock`; commit that with it. Tests run on the SDK's test host, which answers every call as
   the server does.
2. **Format and lint** as the gate does:
   `tools/dev/cargo fmt --manifest-path plugins/Cargo.toml --package __name__` and
   `tools/dev/cargo clippy --manifest-path plugins/Cargo.toml --package __name__ --all-targets -- -D warnings`.
3. **Build the package**: `plugins/fixtures/build`. Nix builds every plugin under `plugins/` and puts this one at
   `__folder__/__name__.wasm`, with its digest in `plugins/fixtures/SHA256SUMS`. The development toolchain has no Wasm
   target, so don't run `cargo build --target wasm32-unknown-unknown` yourself.
4. **Check** with the server's rules: `tools/plugin-kit/check __folder__ __folder__/__name__.wasm`. It fails on anything
   the server would refuse and prints advice a reviewer would give.
