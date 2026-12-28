# Releasing the WordPerch beta

WordPerch uses one public version across the server, web reader, Android apps and iOS apps. The first beta is `0.1.0`. Each `0.x.y` release is a GitHub **prerelease**. Apple expects three numeric components, so the app shows **Beta** alongside the number. The `v2` API and the design work in `docs/v2.0` have their own numbering.

## Before public distribution

Review the [frozen release scope](../v2.0/release-readiness.md#scope-of-010) and [US launch review](../legal/us-launch-review.md) with the owner. The latter includes controls and unresolved questions for counsel. Use the [store candidate guide](store-candidates.md) for native packages. The [documentation site](../site/README.md), [demo](demo.md) and [trailer workspace](../../tools/trailer/README.md) each have separate local previews. A preview does not authorize public hosting, distribution or submission.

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

A push that changes the app also runs two short app tests ([stored_keys.py](../../tools/git-hooks/stored_keys.py)). They make sure that Android and iPhone know every name the app keeps something under, because a phone refuses to save the others. Without Flutter the check says that it didn't run, and the gate does it.

### The address in your commits

If your commits on `origin/main` use a noreply address, a push with another address is refused. A new clone often has the wrong one, because Git falls back to the computer's own. Merges count too, and so do commits that are already on another branch. The check never prints an address, and it doesn't affect someone without commits on `origin/main`. `tools/dev/task start` sets the right address in a clone that has none of its own.

To correct commits that aren't published yet, set the address and write them again. This makes you the author of every commit since then, so use it only when all of them are yours. Give the branch you started from in place of `origin/main` if it was another one:

```sh
git config user.email "$(git log -1 --author="$(git config user.name)" --format=%ae origin/main)"
git rebase --rebase-merges origin/main --exec 'git commit --amend --no-edit --reset-author'
```

If the address came with a branch you started from, move your own commits to a clean one: `git rebase --onto origin/main <old base>`.

Run `lefthook validate` and `python3 -m unittest discover -s tests/integration -p 'test_git_hooks.py'` to check the installation logic against a disposable remote. [Local hooks](https://git-scm.com/docs/githooks) can be bypassed and do not run on GitHub. Check the final squash title and any breaking-change footer in the web UI.

## Review and release

Use the [release plan](planning.md#plan-a-release) to check scope and unresolved dependencies.

1. Run the [local checks](README.md#check-a-change) for the change. Push or merge into `main`.
2. [Google Release Please](https://github.com/googleapis/release-please-action) opens or updates a release PR when it finds releasable changes. Ordinary pushes keep accumulating in that PR. Review the proposed number and changelog, then test the release branch before merging. Leave it open to defer publication.
   - In `apps/flutter`, run `flutter test tool/admin_buttons_test.dart`. It presses every button of every admin page at phone width, with sample data, and fails on one that does nothing.
3. Merge the release PR with its generated title and keep the `autorelease: pending` label intact. On the resulting push to `main`, the same workflow creates the `vX.Y.Z` tag and publishes the GitHub prerelease. Confirm the tag, release notes and successful workflow run. If it fails, check the run and rerun it after fixing the cause. Avoid hand-creating a competing tag.
4. Before a build goes to the App Store or Google Play, walk the [store compliance checklist](../v2.0/platform/store-compliance.md#checklist-for-a-new-extension-point) for anything plugins gained since the last submission, and run [the store build check](../v2.0/platform/store-compliance.md#the-check).
5. [Device distribution](../../deploy/household/README.md) is a separate, explicit step. Use the tested release commit. Android version codes and Apple build numbers must keep increasing independently of the marketing version, also when you [go back to older code](../v2.0/DEVICE_SUPPORT.md#go-back-on-a-phone-or-tv). A GitHub release never installs an APK, uploads to Apple, or updates the reading server. See [device support](../v2.0/DEVICE_SUPPORT.md) for how each device updates, its minimum system, and the candidate record to keep for each update. Every server serves its changelog at `/release-notes`.

For an approved household batch, follow [the one-command update guide](../../deploy/household/README.md#update-the-server-browser-and-iphone-together). Use `./tools/release/household update` for the server, browser and configured iPhone. Use `push-iphone` to retry only the active build on that device. Run these locally. It builds the Rust server with Nix and the Flutter web reader, and `rollback` returns to the previous build.

## Merge the first release

Checked on December 27, 2026. Nothing on the release PR was changed. **Don't merge [PR #1](https://github.com/StevenBuglione/wordperch/pull/1) as it stands**, for two reasons.

**It would close unfinished issues.** Release Please writes ", closes" before every issue that a commit's footer names, also for `Refs #80`. GitHub reads that in the PR's text and closes those issues when the PR is merged. The list grows with every push: on December 27 it went from 31 issues, 17 of them open, to 37 with 29 open. The squash commit takes the PR's text too, so the same words would be there a second time.

**Its list is not the first release's.** Release Please looks back 500 commits. The PR names 201 changes, all from the last day, out of about 2,500 since the start. Raising `commit-search-depth` doesn't help: the whole list would have about 500,000 characters, and a GitHub release holds 125,000.

### On the day

The PR's text is replaced right before the merge. That removes the closing words and the list at once, and needs no change of settings.

1. Stop pushing to `main` until the release is out. Each push writes the PR's text again and undoes step 2.
2. Put [the notes for readers](../v2.0/first-release-notes.md) into the PR's text in place of the list. Keep the first line, both `---` lines, the line below the second one, and the heading `## 0.1.0 (date)` as they are. Release Please finds the version in that heading and makes the release's text from what stands between the two lines.
3. Ask GitHub what it would close. **The answer has to be `0`. With any other answer, don't merge:**

   ```sh
   gh api graphql -f query='{repository(owner:"StevenBuglione",name:"wordperch"){pullRequest(number:1){closingIssuesReferences(first:1){totalCount}}}}' --jq .data.repository.pullRequest.closingIssuesReferences.totalCount
   ```

4. With the owner's yes, merge with a message of your own, so that the PR's text doesn't become the commit's. `HEAD` is the PR's last commit, the one that was tested:

   ```sh
   gh pr merge 1 --squash --match-head-commit HEAD --subject "chore(main): release 0.1.0" --body "The first beta."
   ```

5. Check the workflow run, the tag `v0.1.0`, the release's text, and that no issue was closed. Then go on with [Making a release](../v2.0/platform/server-manager.md#making-a-release). Until the signed files are uploaded, the install command finds nothing.

`/release-notes` on each server shows `CHANGELOG.md`, which still holds the generated list. To show the notes there too, change that file on the PR's branch in step 2, before the checks run on its last commit.

The new text was tried on a copy: the version is still found, and no closing words are left. Editing the PR and merging it weren't tried, because that would be the release itself.

### After the first release

No setting changes the word. Newer versions write ", refs", which closes nothing. Our pinned action, 5.0.2, names such a version in its package file, but the program it ships was built from an older one (17.6.1). In 5.0.3 and later the shipped program has the change. Until we use one of those, every release PR needs steps 1 to 4.

1. The owner allows `googleapis/release-please-action@27f1e904f8f8f51ba798e71484ab92895a74d0dc` (5.0.4) under **Settings → Actions → General**, beside the current one.
2. Change the pin in [the workflow](../../.github/workflows/release-please.yml) and push it to `main`.
3. Check the next release PR with the command above. Then take the old action off the list.

This was read in the code of both versions. The new one hasn't run here.

Rewriting old commits isn't needed, and `Refs #80` stays the right footer.

## Say what's new

The app's Updates page shows what a version brings from the release's own notes. Before packing the [server's bundle](../v2.0/platform/server-manager.md#the-bundle), write `deploy/whats-new/<version>.txt`: one plain sentence per line, for people who read, at most 12 lines of 200 characters. The bundle carries them under its signature. Without that file the page leaves the section out.

## Maintain the configuration

- [Release Please configuration](../../.github/release-please-config.json) defines a single root package. The bootstrap SHA excludes older development commits. The [manifest](../../.github/.release-please-manifest.json) starts at `0.0.0` because there are no previous releases. After the first merge, Release Please maintains it. Leave the bootstrap point in place.
- The version file, `VERSION` at the repository root, supplies the Rust server and Flutter web, Android and Apple packages. The native hosts use Flutter’s build name and number. Run the [release checks](../../tests/integration/test_release.py) after changing the release configuration.
- [Release Please](../../.github/workflows/release-please.yml) is the sole Actions workflow. It uses the repository token on pushes to main. Default token access stays read-only. The release job has write access to contents, issues and pull requests for release branches, tags, releases, PRs and labels. GitHub combines permission to create and approve PRs in one setting. The workflow never approves or merges a PR.
- Allow only the pinned Google action under **Settings → Actions → General**. For an upgrade, verify the upstream tag and commit, allow the new full SHA alongside the current one, update the workflow pin, verify a successful run and remove the previous SHA. Keep local build, lint, packaging and deployment commands out of Actions.
- For a planned 1.0 launch, review compatibility and migration guidance, remove the beta settings and explicitly request `1.0.0` with a `Release-As: 1.0.0` commit footer. Review the proposed release before merging. Reserve that override for an intentional release decision.
