# The offline plugin collection

[WordPerch Plugins](https://github.com/StevenBuglione/wordperch-plugins) owns the twelve implementations, their manifests, tests, listings and build locks. The [collection table](https://github.com/StevenBuglione/wordperch-plugins#the-collection) lists versions, execution requirements and default visibility. This repository owns the [SDK](plugin-kit.md), CLI, execution policy, marketplace and recovery.

## What an installation needs

The server package includes the verified files in [plugins/shelf](../../../plugins/shelf). A new server can list the collection offline. Installation and use still require the usual grants. Network services need their own connectivity. Native programs need a locally built sandbox and separate authorization. No Git checkout, compiler or catalog request is required to load the shelf.

The [lock](../../../plugins/shelf.lock) binds the collection revision, the SDK archive digest, the exact packages, block list and listing. The host also embeds an independent [review ledger](../../../plugins/fixtures/SHA256SUMS). A package built from another commit than the rest is listed under `apart` with its own revision and SDK digest. Video files is one: it needs SDK 2.10.5, which would have changed four other packages without a new version. Only entries under `../shelf/` participate in the shipped-package decision. The Nix package and fixture checks compare both records. Registry credentials, login state and reader content stay out of the snapshot.

## Verify a clean checkout

```bash
tools/plugin-kit/check-shelf
plugins/fixtures/build --check
server=$(nix build --offline --no-link --print-out-paths "$(tools/dev/rust-flake source)#wordperch-server")
"$server/bin/wordperch" plugins shelf
diff -r plugins/shelf "$server/share/wordperch/shelf"
```

Nix needs its toolchain and dependencies prefetched. The fixture command rebuilds examples and host test cases. It verifies the collection without rebuilding or replacing it.

## Review a collection update

1. In an isolated checkout of the collection, review the source commit, SDK pin, changes to grants and notices, default visibility, tests and per-plugin versions. Make any translator or program changes follow [qualification](https://github.com/StevenBuglione/wordperch-plugins/blob/main/docs/qualification.md).
2. Check out that exact revision in a disposable directory. Run `tools/sdk` once with the pinned archive. Run `tools/offline snapshot /path/to/new-archive --revision HEAD`. Store the printed lock digest separately. Compare with a second trusted build before accepting a new digest.
3. Run `tools/offline restore /path/to/new-archive "$DIGEST" /path/to/staged-shelf` and `tools/contracts /path/to/staged-contracts`. Both destinations must be new. Compare the latter with [the test inputs](../../../plugins/contract-fixtures). These are manifests, plain test expectations and synthetic protocol peers. The host tests compare every parsed manifest to its packed component.
4. In an issue worktree, review the differences and stage the complete shelf, its matching lock and test inputs together. Review package hashes using `(cd plugins/fixtures && LC_ALL=C sha256sum -- ../shelf/*.wasm)`. Replace only the shelf rows in the ledger after approving each change. Never grant trust by accepting an automatically rewritten ledger.
5. Run the clean checks above, `tools/dev/rust-gate release` and the sealed marketplace, restore and affected provider tests. Rehearse with a disposable backup. Retain the last verified package and snapshot through rollout. Use the [marketplace recovery path](plugin-marketplace.md) to undo installed updates. Replacing the shelf alone does not roll back an installed plugin or reset user data.

The initial [source revision](https://github.com/StevenBuglione/wordperch-plugins/tree/6ec198585dba00e469a296a031756d202611071c) reproduced all eleven component files, the catalog and the block list byte for byte. Its lock digest is `4bfb0e0687c98a58319d0eed31f291109a90ef19c47b04fd59a09c3cd8052248`. It uses SDK 2.8.2. The export from this checkout advances to 2.8.3 because its build lock and template references changed. It keeps plugin API 2.8. An export since plugin API 2.9 is 2.9.3. 2.9 only adds [word times](reading-aloud.md#when-each-word-is-spoken), so the packages built with 2.8.2 run unchanged. Retain the original SDK pin until a separately reviewed collection update.

[The project checklist](https://github.com/StevenBuglione/wordperch/issues/397) records the local verification boundary. Hosted staging, production trust roots and live vendor runs require their own approval.
