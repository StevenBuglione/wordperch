# Releasing the WordPerch beta

WordPerch uses one public version across the server, web reader, Android apps and iOS apps. The first beta is `0.1.0`. Each `0.x.y` release is a GitHub **prerelease**. Apple expects three numeric components, so the app shows **Beta** alongside the number. The `v2` API and the design work in `docs/v2.0` have their own numbering.

## Write a commit

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for commit subjects and PR titles. Start with a lowercase type, an optional scope, an optional breaking-change marker and a short description. Use a blank line before details and footers.

| Example | Effect after 0.1.0 |
| --- | --- |
| `fix(reader): restore the last page after reopening a book` | 0.1.1 |
| `perf(web): reduce the first chapter download` | 0.1.1 |
| `feat(notes): filter highlights by chapter` | 0.2.0 |
| `feat(sync)!: change the checkpoint format` | 0.2.0 while in beta |
| `docs: explain library pairing` or `ci: update Release Please` | No release on its own |

Use `build`, `chore`, `ci`, `docs`, `refactor`, `revert`, `style` or `test` for other work. For a breaking change, use `!` or a `BREAKING CHANGE:` footer and explain the migration. The highest applicable bump wins across the unreleased changes. GitHub uses **squash merge** with the PR title and body as the default commit message. Keep PRs focused, check the title and keep any migration footer.

## Install the Git hooks

Install [Lefthook](https://lefthook.dev/install/) 2.1 or later and Python 3. Use `brew install lefthook` on macOS or `nix profile install nixpkgs#lefthook` with Nix. From the checkout, run this once per clone.

```sh
./tools/dev/setup-hooks
```

The [installer](../../tools/dev/setup-hooks) migrates the old local WordPerch hook path and preserves unrelated hooks. Linked worktrees share the installation. If another hook manager is active, integrate the [same checks](../../lefthook.yml) there, passing the message file for `commit-msg` and the original Git input stream for `pre-push`.

Lefthook checks the subject on commit and every outgoing branch commit on push, including new branches. History through the Release Please bootstrap commit and Git-generated merge subjects on real merges are exempt. A rejected push lists the offending commit IDs. Correct unpublished subjects locally. If published history conflicts with these checks, coordinate with a maintainer before rewriting anything.

Run `lefthook validate` and `python3 -m unittest discover -s tests/integration -p 'test_git_hooks.py'` to check the installation logic against a disposable remote. [Local hooks](https://git-scm.com/docs/githooks) can be bypassed and do not run on GitHub. Check the final squash title and any breaking-change footer in the web UI.

## Review and release

Use the [release plan](planning.md#plan-a-release) to check scope and unresolved dependencies.

1. Run the [local checks](README.md#check-a-change) for the change. Push or merge into `main`.
2. [Google Release Please](https://github.com/googleapis/release-please-action) opens or updates a release PR when it finds releasable changes. Ordinary pushes keep accumulating in that PR. Review the proposed number and changelog, then test the release branch before merging. Leave it open to defer publication.
3. Merge the release PR with its generated title and keep the `autorelease: pending` label intact. On the resulting push to `main`, the same workflow creates the `vX.Y.Z` tag and publishes the GitHub prerelease. Confirm the tag, release notes and successful workflow run. If it fails, check the run and rerun it after fixing the cause. Avoid hand-creating a competing tag.
4. Before a build goes to the App Store or Google Play, walk the [store compliance checklist](../v2.0/platform/store-compliance.md#checklist-for-a-new-extension-point) for anything plugins gained since the last submission, and run [the store build check](../v2.0/platform/store-compliance.md#the-check).
5. [Device distribution](../../deploy/household/README.md) is a separate, explicit step. Use the tested release commit. Android version codes and Apple build numbers must keep increasing independently of the marketing version. A GitHub release never installs an APK, uploads to Apple, or updates the reading server. See [device support](../v2.0/DEVICE_SUPPORT.md) for how each device updates, its minimum system, and the candidate record to keep for each update. Every server serves its changelog at `/release-notes`.

For an approved household batch, follow [the one-command update guide](../../deploy/household/README.md#update-the-server-browser-and-iphone-together). Use `./tools/release/household update` for the server, browser and configured iPhone. Use `push-iphone` to retry only the active build on that device. Run these locally. It builds the Rust server with Nix and the Flutter web reader, and `rollback` returns to the previous build.

## Say what's new

The app's Updates page shows what a version brings from the release's own notes. Before packing the [server's bundle](../v2.0/platform/server-manager.md#the-bundle), write `deploy/whats-new/<version>.txt`: one plain sentence per line, for people who read, at most 12 lines of 200 characters. The bundle carries them under its signature. Without that file the page leaves the section out.

## Maintain the configuration

- [Release Please configuration](../../.github/release-please-config.json) defines a single root package. The bootstrap SHA excludes older development commits. The [manifest](../../.github/.release-please-manifest.json) starts at `0.0.0` because there are no previous releases. After the first merge, Release Please maintains it. Leave the bootstrap point in place.
- The version file, `VERSION` at the repository root, supplies the Rust server and Flutter web, Android and Apple packages. The native hosts use Flutter’s build name and number. Run the [release checks](../../tests/integration/test_release.py) after changing the release configuration.
- [Release Please](../../.github/workflows/release-please.yml) is the sole Actions workflow. It uses the repository token on pushes to main. Default token access stays read-only. The release job has write access to contents, issues and pull requests for release branches, tags, releases, PRs and labels. GitHub combines permission to create and approve PRs in one setting. The workflow never approves or merges a PR.
- Allow only the pinned Google action under **Settings → Actions → General**. For an upgrade, verify the upstream tag and commit, allow the new full SHA alongside the current one, update the workflow pin, verify a successful run and remove the previous SHA. Keep local build, lint, packaging and deployment commands out of Actions.
- For a planned 1.0 launch, review compatibility and migration guidance, remove the beta settings and explicitly request `1.0.0` with a `Release-As: 1.0.0` commit footer. Review the proposed release before merging. Reserve that override for an intentional release decision.
