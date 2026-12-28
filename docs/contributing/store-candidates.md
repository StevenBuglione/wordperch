# Prepare a store candidate

WordPerch is a client for a reader’s own server. Store testers need a reachable HTTPS server with sample books. The loopback demo and household archives cannot serve as a store submission.

## Build without uploading

Choose a fresh build number for the actual upload. These examples reproduce the build 301 rehearsal.

```sh
WORDPERCH_BUILD_NUMBER=301 tools/dev/flutter-native android-store
WORDPERCH_STORE_BUILD=true WORDPERCH_BUILD_NUMBER=301 tools/dev/flutter-native iphone
```

The second command needs macOS, Xcode and the project’s Mac lock. It produces an unsigned device build for inspection. A distribution archive must also set `WORDPERCH_STORE_BUILD=true`. Check that browsing, developing and installing plugins are unavailable in both store clients using the [plugin review](../v2.0/platform/store-compliance.md). Keep the Apple signing identity and Play upload key outside the checkout.

The first command writes an unsigned Android App Bundle at `apps/flutter/build/native/android-store/reader.aab`. Build 301 produced a readable bundle with Flutter libraries for arm64-v8a, armeabi-v7a and x86_64. Verify the application ID `com.wordperch.app`, version, native libraries and permissions again on the signed build. Follow [Android app signing](https://developer.android.com/studio/publish/app-signing) for the approved Play app. Preserve any existing signing lineage.

## Before testing with other people

- Confirm the organization, bundle identifiers, support contact, privacy URL, age rating, rights and actual distribution territories. Review [Apple’s guidelines](https://developer.apple.com/app-store/review/guidelines/) and [Play setup](https://support.google.com/googleplay/android-developer/answer/9859152).
- Resolve account deletion. The profile reset keeps account and passkey rows in [the server test](../../crates/server/tests/reading_reader_data.rs). Verify full deletion, last-admin recovery and the external request path where required. Avoid advertising profile reset as account deletion.
- Review data flows and permission prompts on both binaries. Complete the privacy disclosures and [Play Data safety](https://support.google.com/googleplay/android-developer/answer/10787469) against observed behavior, including optional providers and diagnostics.
- On supported hardware, test pairing, a full chapter in each mode, background interruptions, headphone controls, screen readers, offline recovery, upgrade and return to a known working version. Recheck the emulator freeze on Android. Record build, transport and device.
- Capture each form factor from the actual store build with synthetic accounts. Keep Studio footage for the website, separate from store screenshots. Provide a review account in the console only, with an isolated server that remains available throughout review.
- Obtain owner authorization separately for TestFlight and Play internal testing. Verify the installed build and recovery on each platform before requesting production review.

## Listing draft

**WordPerch**

Read your own books, one page or one word at a time.

Connect to your WordPerch server and choose how you read. Turn pages, follow a single word at your own pace, or listen with a voice on your device. Save a passage to your notebook and return to it when you’re ready. Sign in with the same reader account to pick up a book on another screen.

Requires access to a WordPerch server with a secure HTTPS address and your own reading material. Books are not included.

## Reviewer walkthrough

Connect using the private review address and account supplied in the console. Open the sample library, select a book and choose Page. Tap to reveal controls, switch to Focus and press play. Pause, choose Listen and start the device voice. Close the book, reopen it and check the saved position. Return to Library to try another title. No personal library or AI subscription is needed.
