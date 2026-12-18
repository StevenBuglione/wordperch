# shared

Only the iOS account sources remain here: [the Swift account runtime](accounts/src/ios/swift) and [its synthetic checks](accounts/src/iosTest/swift/PlanChecks.swift). They move into `apps/flutter/ios` with [#273](https://github.com/StevenBuglione/wordperch/issues/273), because the household release tooling still reads them at this path.

The Android account sources live in the Flutter Android host's [debug source set](../apps/flutter/android/app/src/debug/kotlin), and the message catalogs in [apps/flutter/i18n](../apps/flutter/i18n).
