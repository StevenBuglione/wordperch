import BackgroundTasks
import SwiftUI
import UIKit
import UserNotifications
import WordPerchUI

@main
struct WordPerchApp: App {
    #if DEBUG && WORDPERCH_ACCOUNT_PREVIEW
    init() {
        IosAccountsKt.installAccountPreview(host: PersonalAccountHost())
    }
    #endif

    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            Screens().ignoresSafeArea()
        }
        .onChange(of: phase) { _, now in
            // Leaving WordPerch: ask iOS to let it look for news later, if any kind of alert is on.
            if now == .background { AppDelegate.scheduleCheck() }
        }
    }
}

/// The shared Compose screens; they draw their own safe-area insets.
struct Screens: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> UIViewController {
        MainViewControllerKt.MainViewController()
    }

    func updateUIViewController(_ controller: UIViewController, context: Context) {}
}

/// News while WordPerch is closed: background app refresh, and the relay's wake-ups where the owner turned it on.
final class AppDelegate: NSObject, UIApplicationDelegate {
    static let checkTask = "com.wordperch.app.inbox"

    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.checkTask, using: nil) { task in
            AppDelegate.scheduleCheck()
            task.expirationHandler = { task.setTaskCompleted(success: false) }
            IosBackgroundKt.checkInboxInBackground { ok in
                NSLog("WordPerch: background refresh %@", ok.boolValue ? "reached your server" : "could not reach your server")
                task.setTaskCompleted(success: ok.boolValue)
            }
        }
        return true
    }

    /// iPhone turns sideways unless the reader holds it upright; iPad turns every way.
    func application(_ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        if UIDevice.current.userInterfaceIdiom == .pad { return .all }
        return IosOrientationKt.readerHoldsUpright() ? .portrait : .allButUpsideDown
    }

    /// Asks iOS to run the check in about 15 minutes or later; iOS decides when, from how WordPerch is used.
    static func scheduleCheck() {
        guard IosBackgroundKt.backgroundChecksWanted() else {
            BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: checkTask)
            return
        }
        let request = BGAppRefreshTaskRequest(identifier: checkTask)
        request.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(request)
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        IosBackgroundKt.pushToken(hex: token.map { String(format: "%02x", $0) }.joined())
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        IosBackgroundKt.pushToken(hex: nil)
    }

    /// iOS's own background fetch, which also carries a wake-up in some cases (the simulator delivers one this way).
    func application(_ application: UIApplication, performFetchWithCompletionHandler done: @escaping (UIBackgroundFetchResult) -> Void) {
        NSLog("WordPerch: background fetch")
        IosBackgroundKt.checkInboxInBackground { ok in
            NSLog("WordPerch: background check %@", ok.boolValue ? "reached your server" : "could not reach your server")
            done(ok.boolValue ? .newData : .failed)
        }
    }

    /// The relay's wake-up carries no news; the app reads the Inbox itself and alerts for what this device allows.
    func application(_ application: UIApplication, didReceiveRemoteNotification info: [AnyHashable: Any],
                     fetchCompletionHandler done: @escaping (UIBackgroundFetchResult) -> Void) {
        NSLog("WordPerch: woken to check for news")
        IosBackgroundKt.checkInboxInBackground { ok in
            NSLog("WordPerch: background check %@", ok.boolValue ? "reached your server" : "could not reach your server")
            done(ok.boolValue ? .newData : .failed)
        }
    }
}
