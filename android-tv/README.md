# Wordperch TV Companion

The Kotlin/Compose host shares the private Wordperch gateway with the phone and glasses. It supplies authenticated data, word playback, and D-pad input to a WebView that renders the same TV JavaScript as the desktop preview. Home, Search and Settings are the global destinations. Chapters, Notes and Boards belong to the book page. Jeff can open a match, show a sourced walkthrough, or present a character view or illustration. [Contributor handbook](../docs/contributing/README.md) · [TV user workflows](../docs/contributing/surfaces.md#android-tv)

## Design references

- [Kavita Dashboard and Side Nav](https://wiki.kavitareader.com/guides/features/customization/) informed the dark library, cover shelf, and left navigation.
- [Google JetStream](https://github.com/android/tv-samples/tree/main/JetStreamCompose), [Compose for TV](https://developer.android.com/codelabs/compose-for-tv-introduction), [Android TV focus](https://developer.android.com/design/ui/tv/guides/styles/focus-system), and [10-foot design](https://developer.android.com/design/ui/tv/guides/foundations/design-for-tv) informed spacing and focus behavior.
- [A2UI component concepts](https://a2ui.org/concepts/components/) informed the data-driven board contract.

## Build and verify

Use JDK 17, Gradle 8.14, Android API 36 and build-tools 35.0.0. The Nix build follows the devenv and NixOS Android skills. Import the optional module at android-tv/support/devenv.nix for the SDK. Pass the Nix-patched AAPT2 executable using `-Pandroid.aapt2FromMavenOverride` when using a Nix Android SDK. The build command is `gradle -p android-tv :app:assembleDebug`.

Use the remote to move between the rail, covers, notes, and board steps. Check rightward scrolling, the focused item, Back, opening a real Obsidian note, and reopening a saved board after relaunch. Speak to Jeff in the Wordperch app on Even G2. Start a request with “On the TV” or end with “on the TV.” The TV renders the result and the glasses app handles the conversation and audio. The TV remote handles navigation and inspection.

For tethered QA, start `python3 android-tv/support/preview_proxy.py https://YOUR-GATEWAY/wordperch --ca YOUR-CA.crt`. Run `adb reverse tcp:5187 tcp:5187` and start the debug app with `adb shell am start -n com.wordperch.tv/.MainActivity --es testGateway http://127.0.0.1:5187`. The proxy binds only to workstation loopback and validates HTTPS upstream.

For an independent launch, configure an HTTPS gateway in Settings. Connect the TV to the tailnet when the gateway requires Tailscale. The private test build can use the internal pilot hostname with its verified CA using the Gradle properties `wordperchPilotCa` (certificate path) and `wordperchPilotUrl` (the pilot gateway HTTPS base, including /wordperch). Only that debug hostname trusts the bundled, explicitly supplied CA. Release builds use system HTTPS trust.

## Gateway and Synology

Deploy `server/tv_workspace.py` with the authenticated Wordperch gateway. Set `WORDPERCH_TV_AI_MODEL` to an available model listed by that gateway if the main default model is unsuitable. Image generation defaults to the gateway’s ChatGPT-authenticated Codex profile and uses included Codex limits. Set `WORDPERCH_TV_IMAGE_PROVIDER=endpoint` to use an OpenAI-compatible image-generation endpoint in `WORDPERCH_TV_IMAGE_URL`, model in `WORDPERCH_TV_IMAGE_MODEL`, and optional server-only key in `WORDPERCH_TV_IMAGE_KEY`. It expects base64 image bytes.

The gateway uses its local filesystem for live SQLite. The Synology receives verified, versioned snapshots of the database and Obsidian vault. The database includes saved TV boards and generated images, reading progress, conversations, note receipts, and queued dictations. EPUBs remain in their existing Kavita library or on the device that imported them. [SQLite WAL guidance](https://www.sqlite.org/wal.html)

The hourly `wordperch-nas-backup.timer` on the gateway runs `server/nas_backup.py`. The script copies the live database through SQLite's backup API, verifies the copied database, uploads the archive over SFTP, downloads it to compare hashes, and publishes it by renaming the temporary upload. For a restore drill, extract to a new directory and run `PRAGMA integrity_check` before pointing a test gateway at the recovered database and vault. The recovery point is the most recent successful snapshot.

### 1080p TV emulator on x86-64 Linux

The optional emulator environment includes Google's Android TV 36 image, KVM support on a KVM-enabled host, and the Play Store. Building the expression uses the Android SDK license. Run from the repository root.

```sh
nix-build android-tv/support/emulator.nix -o /tmp/wordperch-tv-sdk
export ANDROID_HOME=/tmp/wordperch-tv-sdk/libexec/android-sdk
export ANDROID_AVD_HOME="${XDG_CONFIG_HOME:-$HOME/.config}/.android/avd"
mkdir -p "$ANDROID_AVD_HOME"
/tmp/wordperch-tv-sdk/bin/avdmanager create avd -n Wordperch_TV_1080p -k 'system-images;android-36;android-tv;x86_64' -d tv_1080p
/tmp/wordperch-tv-sdk/bin/emulator @Wordperch_TV_1080p -gpu software
```

Create the AVD once. Use arrows and Enter for TV navigation. For Google sign-in with a desktop keyboard, close the emulator and set `hw.keyboard=yes` in that AVD’s `config.ini` before relaunching. The primary interface remains a D-pad. The [design review instructions](../docs/tv-redesign/pen/README.md#review-the-scrolling-library-on-an-android-tv) cover the separate debug activity and workstation preview.
