This guide is for the coding agent building this plugin. Follow it from top to bottom. The folder you are in is a Rust
crate on the `__sdk__` SDK. It builds into a WebAssembly component for plugin API 2, and it works as generated:

```bash
wordperch-plugin test
```

Run that after every change. It checks plugin.json, runs the tests, builds the package and checks it with the server's
rules. When something is wrong, it says what to change.
