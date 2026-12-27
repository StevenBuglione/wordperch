import BackgroundTasks

protocol TaskPlanner {
  func cancel(taskRequestWithIdentifier identifier: String)
  func submit(_ request: BGTaskRequest) throws
}

extension BGTaskScheduler: TaskPlanner {}

final class InboxPlan {
  static let task = "com.wordperch.app.inbox"
  static let shared = InboxPlan(BGTaskScheduler.shared)
  private let queue = DispatchQueue(label: "wordperch.inbox", qos: .userInitiated)
  private let planner: TaskPlanner

  init(_ planner: TaskPlanner) { self.planner = planner }

  static var active: Bool {
    let prefs = UserDefaults.standard
    let legacy = prefs.string(forKey: "wordperch.session.cookies")
    let imported = prefs.bool(forKey: "wordperch.transferred")
    return (legacy == "[]" || (legacy == nil && !imported))
      && prefs.string(forKey: "wordperch.alerts.device") == "on"
      && ["on", "background"].contains(prefs.string(forKey: "wordperch.push.state") ?? "")
  }

  func renew() {
    queue.async { [planner] in
      planner.cancel(taskRequestWithIdentifier: Self.task)
      guard Self.active else { return }
      let request = BGAppRefreshTaskRequest(identifier: Self.task)
      request.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
      try? planner.submit(request)
    }
  }
}
