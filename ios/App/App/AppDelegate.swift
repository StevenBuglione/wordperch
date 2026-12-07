import UIKit
import Capacitor

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?
    ) -> Bool {
        let window = UIWindow(frame: UIScreen.main.bounds)
        window.rootViewController = ReaderController()
        window.makeKeyAndVisible()
        self.window = window
        AssistantAudio.shared.restore()
        return true
    }
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
                     completionHandler: @escaping () -> Void) {
        if identifier == AssistantAudio.identifier { AssistantAudio.shared.restore(completion:completionHandler) }
        else { completionHandler() }
    }
}
