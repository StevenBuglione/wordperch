import BackgroundTasks
import UIKit
import UserNotifications

typealias FlutterResult = (Any?) -> Void
protocol FlutterBinaryMessenger {}
let FlutterMethodNotImplemented = "not implemented"

struct NoMessenger: FlutterBinaryMessenger {}

struct FlutterMethodCall {
  let method: String
  let arguments: Any?
}

final class FlutterMethodChannel {
  static var opened: FlutterMethodChannel?
  private var handler: ((FlutterMethodCall, @escaping FlutterResult) -> Void)?
  init(name: String, binaryMessenger: FlutterBinaryMessenger) { Self.opened = self }
  func setMethodCallHandler(_ handler: @escaping (FlutterMethodCall, @escaping FlutterResult) -> Void) {
    self.handler = handler
  }
  func call(_ method: String, _ arguments: [String: Any], _ reply: @escaping FlutterResult = { _ in }) {
    handler?(FlutterMethodCall(method: method, arguments: arguments), reply)
  }
}

struct FlutterError {
  let code: String
  let message: String?
  let details: Any?
}

final class InboxRefresh {
  static func schedule() {}
}

final class SilentPlanner: TaskPlanner {
  func cancel(taskRequestWithIdentifier identifier: String) { DispatchSemaphore(value: 0).wait() }
  func submit(_ request: BGTaskRequest) throws {}
}

final class NotingPlanner: TaskPlanner {
  private let lock = NSLock()
  private var noted: [String] = []
  var said: [String] { lock.withLock { noted } }
  func cancel(taskRequestWithIdentifier identifier: String) {
    Thread.sleep(forTimeInterval: 0.01)
    lock.withLock { noted.append("cancel") }
  }
  func submit(_ request: BGTaskRequest) throws {
    let minutes = Int(((request.earliestBeginDate?.timeIntervalSinceNow ?? 0) / 60).rounded())
    lock.withLock { noted.append("\(request.identifier) in \(minutes)") }
  }
}

final class SilentCenter: AlertCenter {
  func add(_ request: UNNotificationRequest, withCompletionHandler done: (@Sendable (Error?) -> Void)?) { never() }
  func removePendingNotificationRequests(withIdentifiers ids: [String]) { never() }
  private func never() { DispatchSemaphore(value: 0).wait() }
}

final class WatchedCenter: AlertCenter {
  private let system = UNUserNotificationCenter.current()
  private let lock = NSLock()
  private var slowest = 0.0, refused: [String] = []
  func add(_ request: UNNotificationRequest, withCompletionHandler done: (@Sendable (Error?) -> Void)?) {
    system.add(request) { error in
      if let error { self.lock.withLock { self.refused.append("\(error)") } }
      done?(error)
    }
  }
  func removePendingNotificationRequests(withIdentifiers ids: [String]) {
    let asked = Date()
    system.removePendingNotificationRequests(withIdentifiers: ids)
    lock.withLock { slowest = max(slowest, Date().timeIntervalSince(asked)) }
  }
  var told: String {
    lock.withLock { "slowest removal \(Int(slowest * 1000)) ms, \(refused.count) refused\(refused.first.map { ": " + $0 } ?? "")" }
  }
}

@main
final class AlertCheckApp: UIResponder, UIApplicationDelegate {
  var window: UIWindow?
  private let system = UNUserNotificationCenter.current()
  private let watched = WatchedCenter()
  private var bridge: AlertBridge?

  func application(_ application: UIApplication,
                   didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
    window = UIWindow(frame: UIScreen.main.bounds)
    window?.rootViewController = UIViewController()
    window?.makeKeyAndVisible()
    Task { @MainActor in
      if ProcessInfo.processInfo.environment["ANSWERING_ONLY"] == nil { await self.aSilentServiceStopsNothing() }
      await self.theNextCheckIsPlannedElsewhere()
      await self.faceIDIsAskedElsewhere()
      await self.theLastWordCounts()
      self.say("Alert checks passed")
      exit(0)
    }
    return true
  }

  private func say(_ words: String) {
    print(words)
    fflush(stdout)
  }

  private func fail(_ why: String) -> Never {
    say("Alert checks failed: \(why)")
    exit(1)
  }

  private func pause(_ seconds: Double) async { try? await Task.sleep(nanoseconds: UInt64(seconds * 1e9)) }

  private func remind(_ hours: [Int], _ title: String) {
    let now = Date().timeIntervalSince1970
    FlutterMethodChannel.opened!.call(
      "reminders", ["times": hours.map { NSNumber(value: now + Double($0) * 3600) }, "title": title, "body": "Body"])
  }

  @MainActor private func aSilentServiceStopsNothing() async {
    bridge = AlertBridge(NoMessenger(), center: SilentCenter())
    var answered = 0, longest = 0.0, last = Date()
    let beat = Timer.scheduledTimer(withTimeInterval: 0.02, repeats: true) { _ in
      longest = max(longest, Date().timeIntervalSince(last))
      last = Date()
    }
    for _ in 0..<5 {
      FlutterMethodChannel.opened!.call("reminders", ["times": [NSNumber(value: Date().timeIntervalSince1970 + 60)],
                                                       "title": "Title", "body": "Body"]) { _ in answered += 1 }
      FlutterMethodChannel.opened!.call("show", ["id": "one", "title": "Title", "body": "Body"])
    }
    await pause(2)
    beat.invalidate()
    guard answered == 5 else { fail("the app was left waiting for a silent service") }
    guard longest < 0.5 else { fail("the main thread stood still for \(longest) s") }
    say("Silent service: the main thread went on, longest gap \(Int(longest * 1000)) ms")
  }

  @MainActor private func theNextCheckIsPlannedElsewhere() async {
    let prefs = UserDefaults.standard
    for (key, value) in ["session.cookies": "[]", "alerts.device": "on", "push.state": "on"] {
      prefs.set(value, forKey: "wordperch." + key)
    }
    let asked = Date(), silent = InboxPlan(SilentPlanner())
    for _ in 0..<5 { silent.renew() }
    guard Date().timeIntervalSince(asked) < 0.5 else { fail("planning a check waited for a silent service") }
    let noting = NotingPlanner(), plan = InboxPlan(noting)
    for _ in 0..<3 { plan.renew() }
    await pause(1)
    prefs.set("off", forKey: "wordperch.alerts.device")
    plan.renew()
    await pause(1)
    let once = ["cancel", "com.wordperch.app.inbox in 15"]
    guard noting.said == once + once + once + ["cancel"] else { fail("checks were planned as \(noting.said)") }
    say("Next check: planned three times in order, then taken back")
  }

  @MainActor private func faceIDIsAskedElsewhere() async {
    let face = BiometricsBridge(NoMessenger())
    var answer: Any?
    FlutterMethodChannel.opened!.call("available", [:]) { answer = $0 }
    guard answer == nil else { fail("Face ID was asked for on the main thread") }
    for _ in 0..<300 where answer == nil { await pause(0.1) }
    guard let kind = answer as? String, ["face", "fingerprint", "none"].contains(kind) else {
      fail("Face ID answered \(answer ?? "nothing")")
    }
    withExtendedLifetime(face) {}
    say("Face ID: answered \(kind) without holding up the main thread")
  }

  private func pending() async -> [String] {
    await system.pendingNotificationRequests()
      .filter { $0.identifier.hasPrefix("reminder-") }
      .sorted { $0.identifier < $1.identifier }
      .map { request in
        let wait = (request.trigger as? UNTimeIntervalNotificationTrigger)?.timeInterval ?? 0
        return "\(request.content.title)@\(Int((wait / 3600).rounded()))"
      }
  }

  private func expect(_ wanted: [String], _ when: String, within seconds: Int = 5) async {
    var found: [String] = []
    for _ in 0..<(seconds * 10) {
      found = await pending()
      if found == wanted { break }
      await pause(0.1)
    }
    await pause(0.5)
    found = await pending()
    guard found == wanted else { fail("\(when): \(found) instead of \(wanted); \(watched.told)") }
    say("Reminders \(when): \(found.isEmpty ? "none" : found.joined(separator: ", "))")
  }

  @MainActor private func theLastWordCounts() async {
    guard (try? await system.requestAuthorization(options: [.alert, .sound])) == true else {
      fail("reminders aren't allowed here")
    }
    let allowed = await system.notificationSettings().authorizationStatus
    guard allowed == .authorized else { fail("reminders aren't allowed: \(allowed.rawValue)") }
    say("Permission: given")
    bridge = AlertBridge(NoMessenger(), center: watched)
    for _ in 0..<30 {
      remind([1, 2, 3], "First")
      await pause(1)
      if await pending().count == 3 { break }
    }
    await expect(["First@1", "First@2", "First@3"], "set")
    say("Notification service: \(watched.told)")
    remind([4], "Second")
    await expect(["Second@4"], "changed")
    remind([], "")
    await expect([], "removed")
    for round in 1...40 { remind(Array(1...(round % 4 + 1)), "Round \(round)") }
    await expect(["Round 40@1"], "after 40 quick changes")
    for _ in 0..<20 {
      remind([1, 2], "Kept")
      remind([], "")
    }
    await expect([], "set and removed 20 times")
    for _ in 0..<20 {
      remind([], "")
      remind([5, 6], "Kept")
    }
    await expect(["Kept@5", "Kept@6"], "removed and set 20 times")
    remind([], "")
    await expect([], "at the end")
  }
}
