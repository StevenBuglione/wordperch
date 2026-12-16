import BackgroundTasks
import Flutter
import UIKit
import UserNotifications

/// The reader initiates permission requests. A silent server wake-up never
/// contains Inbox data and can never prompt for notification permission.
final class AlertBridge: NSObject, UNUserNotificationCenterDelegate {
  private let center = UNUserNotificationCenter.current()
  private let channel: FlutterMethodChannel
  private var waiting: FlutterResult?
  private var generation = 0

  init(_ messenger: FlutterBinaryMessenger, background: Bool = false) {
    channel = FlutterMethodChannel(name: "wordperch/alerts", binaryMessenger: messenger)
    super.init()
    if !background { center.delegate = self }
    channel.setMethodCallHandler { [weak self] call, result in
      guard let self else { result(nil); return }
      let args = call.arguments as? [String: Any]
      switch call.method {
      case "device":
        result(["name": String(UIDevice.current.name.prefix(64)),
                "form": UIDevice.current.userInterfaceIdiom == .pad ? "tablet" : "phone"])
        return
      case "show":
        if let id = args?["id"] as? String {
          self.show(id, args, nil)
        }
      case "allow" where !background:
        self.center.requestAuthorization(options: [.alert, .sound]) { granted, _ in
          DispatchQueue.main.async { result(granted) }
        }
        return
      case "reminders" where !background:
        self.removeReminders()
        let now = Date().timeIntervalSince1970
        for (index, value) in ((args?["times"] as? [NSNumber]) ?? []).prefix(8).enumerated() {
          let wait = value.doubleValue - now
          if wait >= 1 {
            self.show("reminder-\(index)", args, UNTimeIntervalNotificationTrigger(timeInterval: wait, repeats: false))
          }
        }
      case "subscribe" where !background:
        guard args?["relay"] as? Bool == true else { result(nil); return }
        self.token(nil)
        self.waiting = result
        let mine = self.generation
        UIApplication.shared.registerForRemoteNotifications()
        DispatchQueue.main.asyncAfter(deadline: .now() + 20) { [weak self] in
          if self?.generation == mine { self?.token(nil) }
        }
        return
      case "unsubscribe" where !background:
        self.token(nil)
        UIApplication.shared.unregisterForRemoteNotifications()
      case "background" where !background:
        InboxRefresh.schedule()
      default: result(FlutterMethodNotImplemented); return
      }
      result(nil)
    }
  }

  private func show(_ id: String, _ args: [String: Any]?, _ trigger: UNNotificationTrigger?) {
    guard let title = args?["title"] as? String, let body = args?["body"] as? String else { return }
    let content = UNMutableNotificationContent()
    content.title = title
    content.body = body
    center.add(UNNotificationRequest(identifier: id, content: content, trigger: trigger), withCompletionHandler: nil)
  }

  private func removeReminders() {
    center.removePendingNotificationRequests(withIdentifiers: (0..<8).map { "reminder-\($0)" })
  }

  func userNotificationCenter(_ center: UNUserNotificationCenter,
      willPresent notification: UNNotification,
      withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
    completionHandler([.banner, .list])
  }

  func token(_ data: Data?) {
    generation += 1
    let result = waiting
    waiting = nil
    guard let data else { result?(nil); return }
    result?(["transport": "relay", "endpoint": data.map { String(format: "%02x", $0) }.joined()])
  }
}
