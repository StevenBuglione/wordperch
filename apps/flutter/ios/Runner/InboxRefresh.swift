import BackgroundTasks
import Flutter
import UIKit

/// One system-scheduled Inbox read with the same protected session and
/// local delivery policy as the foreground reader.
final class InboxRefresh {
  private static let task = "com.wordperch.app.inbox"
  private var running: FlutterEngine?
  private var bridge: AlertBridge?
  private var completed: ((Bool) -> Void)?

  private static var active: Bool {
    let prefs = UserDefaults.standard
    let legacy = prefs.string(forKey: "wordperch.session.cookies")
    let imported = prefs.bool(forKey: "wordperch.transferred")
    return (legacy == "[]" || (legacy == nil && !imported))
      && prefs.string(forKey: "wordperch.alerts.device") == "on"
      && ["on", "background"].contains(prefs.string(forKey: "wordperch.push.state") ?? "")
  }

  static func schedule() {
    BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: task)
    guard active else { return }
    let request = BGAppRefreshTaskRequest(identifier: task)
    request.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
    try? BGTaskScheduler.shared.submit(request)
  }

  func register() {
    BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.task, using: .main) { [weak self] task in
      Self.schedule()
      guard let self, self.running == nil else { task.setTaskCompleted(success: false); return }
      self.check { task.setTaskCompleted(success: $0) }
      task.expirationHandler = { [weak self, weak engine = self.running] in
        DispatchQueue.main.async {
          if let engine { self?.finish(engine, false) }
        }
      }
    }
  }

  func check(_ done: @escaping (Bool) -> Void) {
    let prefs = UserDefaults.standard
    guard Self.active, running == nil, let namespace = prefs.string(forKey: "wordperch.keychain.namespace")
    else { done(false); return }
    let engine = FlutterEngine(name: "wordperch-inbox", project: nil, allowHeadlessExecution: true)
    running = engine
    completed = done
    guard engine.run(withEntrypoint: "checkInbox") else { finish(engine, false); return }
    GeneratedPluginRegistrant.register(with: engine)
    let messenger = engine.binaryMessenger
    bridge = AlertBridge(messenger, background: true)
    FlutterMethodChannel(name: "wordperch/installation", binaryMessenger: messenger)
      .setMethodCallHandler { call, reply in
        if call.method == "namespace" { reply(namespace) } else { reply(FlutterMethodNotImplemented) }
      }
    FlutterMethodChannel(name: "wordperch/inbox", binaryMessenger: messenger)
      .setMethodCallHandler { [weak self, weak engine] call, reply in
        guard let self, let engine, engine === self.running else { reply(nil); return }
        switch call.method {
        case "current":
          var values: [String: String] = [:]
          for (key, value) in prefs.dictionaryRepresentation()
            where key.hasPrefix("wordperch.alerts.") || key.hasPrefix("wordperch.push.") {
            values[String(key.dropFirst("wordperch.".count))] = value as? String
          }
          reply(values)
        case "active": reply(Self.active)
        case "seen":
          let key = "wordperch.alerts.seen"
          if Self.active, let seen = call.arguments as? Int, seen > (Int(prefs.string(forKey: key) ?? "") ?? 0) {
            prefs.set(String(seen), forKey: key)
          }
          reply(nil)
        case "done":
          reply(nil)
          DispatchQueue.main.async { self.finish(engine, call.arguments as? Bool == true) }
        default: reply(FlutterMethodNotImplemented)
        }
      }
    DispatchQueue.main.asyncAfter(deadline: .now() + 25) { [weak self, weak engine] in
      if let engine { self?.finish(engine, false) }
    }
  }

  private func finish(_ engine: FlutterEngine, _ ok: Bool) {
    guard engine === running else { return }
    let done = completed
    completed = nil
    bridge = nil
    running = nil
    engine.destroyContext()
    done?(ok)
  }
}
