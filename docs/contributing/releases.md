# Releasing the WordPerch beta

WordPerch uses one public version across the Kotlin server, web reader, Android apps and iOS apps. The first beta is `0.1.0`. Each `0.x.y` release is a GitHub **prerelease**. Apple expects three numeric components, so the app shows **Beta** alongside the number. The `v2` API and the design work in `docs/v2.0` have their own numbering.

## Write a commit

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for commit subjects and PR titles. Start with a lowercase type, an optional scope, an optional breaking-change marker and a short description. Use a blank line before details and footers.

| Example | Effect after 0.1.0 |
| --- | --- |
| `fix(reader): restore the last page after reopening a book` | 0.1.1 |
| `perf(web): reduce the first chapter download` | 0.1.1 |
| `feat(notes): filter highlights by chapter` | 0.2.0 |
| `feat(sync)!: change the checkpoint format` | 0.2.0 while in beta |
| `docs: explain library pairing` or `ci: update Release Please` | No release on its own |

Use `build`, `chore`, `ci`, `docs`, `refactor`, `revert`, `style` or `test` for other work. For a breaking change, use `!` or a `BREAKING CHANGE:` footer and explain the migration. The highest applicable bump wins across the unreleased changes. Keep PRs focused and **squash merge** with a conventional title. Review the default squash body and keep any migration footer.

To check subjects in a fresh clone, first check for existing hooks with `git config --get core.hooksPath` and inspect `.git/hooks`. If you already have hooks, integrate [the subject check](../../tools/git-hooks/commit-msg) into your existing setup. Otherwise run the following once.

```sh
git config --local core.hooksPath tools/git-hooks
```

This check runs on the contributor's machine. GitHub accepts direct pushes, so review the final commit subject before merging.

## Review and release

1. Run the [local checks](README.md#check-a-change) for the change. Push or merge into `main`.
2. [Google Release Please](https://github.com/googleapis/release-please-action) opens or updates a release PR when it finds releasable changes. Ordinary pushes keep accumulating in that PR. Review the proposed number and changelog, then test the release branch before merging. Leave it open to defer publication.
3. Merge the release PR with its generated title and keep the `autorelease: pending` label intact. On the resulting push to `main`, the same workflow creates the `vX.Y.Z` tag and publishes the GitHub prerelease. Confirm the tag, release notes and successful workflow run. If it fails, check the run and rerun it after fixing the cause. Avoid hand-creating a competing tag.
4. [Device distribution](../../deploy/household/README.md) is a separate, explicit step. Use the tested release commit. Android version codes and Apple build numbers must keep increasing independently of the marketing version. A GitHub release never installs an APK, uploads to Apple, or updates the reading server.

## Maintain the configuration

- [Release Please configuration](../../.github/release-please-config.json) defines a single root package. The bootstrap SHA excludes older development commits. The [manifest](../../.github/.release-please-manifest.json) starts at `0.0.0` because there are no previous releases. After the first merge, Release Please maintains it. Leave the bootstrap point in place.
- [The version file](../../gradle/wordperch-version.txt) supplies the Gradle builds and shared Compose version label. Release Please also updates the marked marketing version in [XcodeGen](../../apps/ios/project.yml). Keep its marker intact. The local archive script verifies the built app against the version file.
- [Release Please](../../.github/workflows/release-please.yml) is the sole Actions workflow. It uses the repository token on pushes to main. Default token access stays read-only. The release job has write access to contents, issues and pull requests for release branches, tags, releases, PRs and labels. GitHub combines permission to create and approve PRs in one setting. The workflow never approves or merges a PR.
- Allow only the pinned Google action under **Settings → Actions → General**. For an upgrade, verify the upstream tag and commit, allow the new full SHA alongside the current one, update the workflow pin, verify a successful run and remove the previous SHA. Keep local build, lint, packaging and deployment commands out of Actions.
- For a planned 1.0 launch, review compatibility and migration guidance, remove the beta settings and explicitly request `1.0.0` with a `Release-As: 1.0.0` commit footer. Review the proposed release before merging. Reserve that override for an intentional release decision.
