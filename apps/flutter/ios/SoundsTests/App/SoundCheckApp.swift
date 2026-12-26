import UIKit

@main
final class SoundCheckApp: UIResponder, UIApplicationDelegate {
  var window: UIWindow?
  private let fetch = SoundFetch.shared

  func application(_ application: UIApplication,
                   didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
    window = UIWindow(frame: UIScreen.main.bounds)
    window?.rootViewController = UIViewController()
    window?.makeKeyAndVisible()
    note("launched in \(application.applicationState == .background ? "the background" : "front")")
    fetch.wake()
    let given = UserDefaults.standard
    switch given.string(forKey: "stage") {
    case "order": order(given)
    case "leave":
      order(given)
      DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
        given.set("bob", forKey: "wordperch.notes.lastReader")
        self.fetch.reader("bob")
      }
    case "look": look()
    default: break
    }
    return true
  }

  func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
                   completionHandler: @escaping () -> Void) {
    note("woken")
    if !fetch.handle(identifier, completionHandler) { completionHandler() }
  }

  func applicationDidEnterBackground(_ application: UIApplication) { note("background") }

  private func order(_ given: UserDefaults) {
    let recording = given.string(forKey: "recording")!, bytes = Int64(given.integer(forKey: "bytes"))
    given.set("ann", forKey: "wordperch.notes.lastReader")
    given.set(#"[{"owner":"ann","recording":"\#(recording)"}]"#, forKey: "wordperch.saved.recordings")
    let orders = (0..<given.integer(forKey: "parts")).map { part in
      SoundOrder(key: UUID().uuidString, owner: "ann", recording: recording, part: part,
                 address: URL(string: "http://localhost:\(given.integer(forKey: "port"))/\(recording)/\(part)")!,
                 bytes: bytes, tag: part == given.integer(forKey: "half") ? "\"one\"" : nil, metered: false)
    }
    fetch.order(orders, cookie: given.string(forKey: "cookie")) { self.note("ordered") }
  }

  private func look() {
    fetch.look("ann") { seen in
      let data = try! JSONSerialization.data(withJSONObject: seen, options: [.sortedKeys])
      try! data.write(to: Self.support.appendingPathComponent("seen.json"))
    }
  }

  private static let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]

  private func note(_ what: String) {
    let file = Self.support.appendingPathComponent("check.log")
    try? FileManager.default.createDirectory(at: Self.support, withIntermediateDirectories: true)
    let before = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
    try? "\(before)\(Date().timeIntervalSince1970) \(what)\n".write(to: file, atomically: true, encoding: .utf8)
  }
}
