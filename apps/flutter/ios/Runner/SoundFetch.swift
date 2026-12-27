import Foundation
import Security

final class SoundFetch: NSObject, URLSessionDownloadDelegate {
  static let shared = SoundFetch()
  private static let free = "com.wordperch.app.sounds.free", any = "com.wordperch.app.sounds.any"
  private static let cookie = "cookie"

  private let queue = DispatchQueue(label: "com.wordperch.app.sounds", qos: .utility)
  private lazy var line: OperationQueue = {
    let line = OperationQueue()
    line.maxConcurrentOperationCount = 1
    line.underlyingQueue = queue
    return line
  }()
  private lazy var shelf = SoundShelf(
    FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0])
  private var sessions: [String: URLSession] = [:]
  private var running: [String: URLSessionDownloadTask] = [:]
  private var pausing: Set<String> = []
  private var done: [String: () -> Void] = [:]
  private var asked = false, ready = false
  private var told = Date.distantPast
  var changed: (() -> Void)?

  func order(_ orders: [SoundOrder], cookie: String?, _ done: @escaping () -> Void) {
    queue.async {
      self.take(orders, cookie)
      DispatchQueue.main.async(execute: done)
    }
  }

  func look(_ owner: String, _ seen: @escaping ([String: Any]) -> Void) {
    queue.async {
      let found = self.look(owner)
      DispatchQueue.main.async { seen(found) }
    }
  }

  func stop(_ recording: String?, _ done: @escaping () -> Void) {
    queue.async {
      self.end { recording == nil || $0.recording == recording }
      DispatchQueue.main.async(execute: done)
    }
  }

  func wake() {
    queue.async {
      if !self.shelf.orders.isEmpty { self.open() }
    }
  }

  func handle(_ session: String, _ finished: @escaping () -> Void) -> Bool {
    guard session == Self.free || session == Self.any else { return false }
    queue.async {
      self.done[session] = finished
      self.open()
    }
    return true
  }

  func reader(_ owner: String?) {
    queue.async { self.end { $0.owner != owner } }
  }

  private func open() {
    guard !asked else { return }
    asked = true
    let group = DispatchGroup()
    for name in [Self.free, Self.any] {
      let setup = URLSessionConfiguration.background(withIdentifier: name)
      setup.isDiscretionary = false
      setup.sessionSendsLaunchEvents = true
      setup.httpShouldSetCookies = false
      setup.httpCookieStorage = nil
      setup.urlCache = nil
      setup.httpMaximumConnectionsPerHost = SoundShelf.atOnce
      if name == Self.free {
        setup.allowsCellularAccess = false
        setup.allowsExpensiveNetworkAccess = false
        setup.allowsConstrainedNetworkAccess = false
      }
      let session = URLSession(configuration: setup, delegate: self, delegateQueue: line)
      sessions[name] = session
      group.enter()
      session.getAllTasks { tasks in
        self.queue.async {
          for case let task as URLSessionDownloadTask in tasks where task.state != .completed {
            if let key = task.taskDescription, self.shelf.orders.contains(where: { $0.key == key && $0.answer == nil }) {
              self.running[key] = task
            } else {
              task.cancel()
            }
          }
          group.leave()
        }
      }
    }
    group.notify(queue: queue) {
      self.ready = true
      self.start()
    }
  }

  private func take(_ orders: [SoundOrder], _ cookie: String?) {
    end { order in orders.contains { $0.owner != order.owner } }
    Secret.put(Self.cookie, cookie.map { Data($0.utf8) })
    let changes = shelf.add(orders)
    forget(changes.dropped)
    changes.renewed.forEach(pause)
    open()
    start()
  }

  private func look(_ owner: String) -> [String: Any] {
    var have: [String: Int64] = [:]
    for order in shelf.orders where order.owner == owner {
      if have[order.recording] == nil { have[order.recording] = shelf.have(order.recording) }
      have[order.recording]! += running[order.key]?.countOfBytesReceived ?? 0
    }
    let answers = shelf.take(owner).map { order -> [String: Any?] in
      ["recording": order.recording, "part": order.part, "status": order.answer!.status,
       "code": order.answer!.code, "tag": order.answer!.tag, "stored": order.answer!.stored]
    }
    let waits = Set(shelf.orders.filter { $0.owner == owner && $0.answer == nil && $0.tries > 0 }.map(\.recording))
    return ["answers": answers, "have": have, "waits": Array(waits)]
  }

  private func end(_ gone: (SoundOrder) -> Bool) {
    forget(shelf.drop(gone))
    if shelf.orders.isEmpty { Secret.clear() }
    start()
  }

  private func forget(_ keys: [String]) {
    for key in keys {
      if let task = running.removeValue(forKey: key) { drop(task) }
      pausing.remove(key)
      Secret.put(key, nil)
    }
  }

  private func drop(_ task: URLSessionTask) {
    task.taskDescription = nil
    task.cancel()
  }

  private func waiting(_ key: String) -> SoundOrder? {
    shelf.orders.first { $0.key == key && $0.answer == nil }
  }

  private func pause(_ key: String) {
    guard let task = running[key], pausing.insert(key).inserted else { return }
    task.cancel { data in
      self.queue.async {
        guard let data, self.waiting(key)?.from == 0,
              self.running[key] == nil || self.running[key] === task else { return }
        Secret.put(key, data)
      }
    }
  }

  private func start() {
    guard ready else { return }
    let next = shelf.next
    for key in running.keys where !next.contains(where: { $0.key == key }) { pause(key) }
    while running.count < SoundShelf.handed, let order = shelf.next.first(where: { running[$0.key] == nil }) {
      launch(order.key)
    }
  }

  private func launch(_ key: String) {
    guard let order = shelf.begin(key), let session = sessions[order.metered ? Self.any : Self.free] else { return }
    let task: URLSessionDownloadTask
    if order.from == 0, let left = Secret.get(key) {
      task = session.downloadTask(withResumeData: left)
    } else {
      guard let cookie = Secret.get(Self.cookie).flatMap({ String(data: $0, encoding: .utf8) }) else {
        settle(key, SoundAnswer(status: 401, code: nil, tag: nil, stored: false))
        return tell(true)
      }
      var request = URLRequest(url: order.address)
      request.httpShouldHandleCookies = false
      request.setValue(cookie, forHTTPHeaderField: "Cookie")
      if order.from > 0, let tag = order.tag {
        request.setValue("bytes=\(order.from)-", forHTTPHeaderField: "Range")
        request.setValue(tag, forHTTPHeaderField: "If-Range")
      }
      task = session.downloadTask(with: request)
    }
    Secret.put(key, nil)
    task.taskDescription = key
    task.countOfBytesClientExpectsToReceive = order.bytes - order.from
    if order.tries > 0 { task.earliestBeginDate = Date().addingTimeInterval(SoundShelf.rest(order.tries)) }
    running[key] = task
    task.resume()
  }

  private func settle(_ key: String, _ answer: SoundAnswer) {
    if answer.status == 401 { Secret.put(Self.cookie, nil) }
    forget(shelf.answer(key, answer))
  }

  private func tell(_ now: Bool) {
    guard now || Date().timeIntervalSince(told) >= 1 else { return }
    told = Date()
    DispatchQueue.main.async { self.changed?() }
  }

  func urlSession(_ session: URLSession, downloadTask task: URLSessionDownloadTask,
                  didFinishDownloadingTo location: URL) {
    guard let key = task.taskDescription, let order = waiting(key) else { return }
    let known = UserDefaults.standard
    guard SoundShelf.belongs(order, reader: known.string(forKey: "wordperch.notes.lastReader"),
                             kept: known.string(forKey: "wordperch.saved.recordings")) else {
      forget(shelf.drop { $0.key == key })
      return
    }
    let response = task.response as? HTTPURLResponse
    let reply = SoundReply(status: response?.statusCode ?? 0, tag: response?.value(forHTTPHeaderField: "ETag"),
                           host: response?.url?.host, code: Self.code(location, response),
                           start: Self.start(response?.value(forHTTPHeaderField: "Content-Range")))
    switch shelf.store(location, order, reply) {
    case .answer(let answer): settle(key, answer)
    case .later: shelf.later(key)
    case .again: try? FileManager.default.removeItem(at: shelf.file(order))
    }
  }

  private static func start(_ range: String?) -> Int64? {
    guard let range, range.hasPrefix("bytes ") else { return nil }
    return range.dropFirst(6).split(separator: "-").first.flatMap { Int64($0) }
  }

  private static func code(_ location: URL, _ response: HTTPURLResponse?) -> String? {
    guard let response, response.statusCode >= 400,
          let file = try? FileHandle(forReadingFrom: location) else { return nil }
    defer { try? file.close() }
    guard let data = try? file.read(upToCount: 4096),
          let body = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
    return body["code"] as? String
  }

  func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData: Int64,
                  totalBytesWritten: Int64, totalBytesExpectedToWrite: Int64) {
    tell(false)
  }

  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    guard let key = task.taskDescription else { return }
    let order = waiting(key), error = error as NSError?
    let left = order?.from == 0 ? error?.userInfo[NSURLSessionDownloadTaskResumeData] as? Data : nil
    if let other = running[key], other !== task {
      guard let left else { return }
      drop(other)
      running.removeValue(forKey: key)
      Secret.put(key, left)
      return start()
    }
    running.removeValue(forKey: key)
    pausing.remove(key)
    if order != nil, let error {
      if let left { Secret.put(key, left) }
      if Self.full(error) {
        settle(key, SoundAnswer(status: 0, code: "room", tag: nil, stored: false))
      } else if error.domain != NSURLErrorDomain || error.code != NSURLErrorCancelled {
        shelf.later(key)
      }
    }
    tell(true)
    start()
  }

  private static func full(_ error: NSError) -> Bool {
    if error.domain == NSPOSIXErrorDomain { return error.code == Int(ENOSPC) }
    if error.domain == NSCocoaErrorDomain { return error.code == NSFileWriteOutOfSpaceError }
    if error.domain == NSURLErrorDomain, error.code == NSURLErrorCannotWriteToFile { return true }
    return (error.userInfo[NSUnderlyingErrorKey] as? NSError).map(full) ?? false
  }

  func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
    guard let name = session.configuration.identifier, let finished = done.removeValue(forKey: name) else { return }
    DispatchQueue.main.async(execute: finished)
  }
}

private enum Secret {
  private static func item(_ name: String) -> [CFString: Any] {
    [kSecClass: kSecClassGenericPassword, kSecAttrService: "com.wordperch.app.sounds", kSecAttrAccount: name]
  }

  static func clear() {
    let all: [CFString: Any] = [kSecClass: kSecClassGenericPassword, kSecAttrService: "com.wordperch.app.sounds"]
    SecItemDelete(all as CFDictionary)
  }

  static func get(_ name: String) -> Data? {
    var found: CFTypeRef?
    let asked = item(name).merging([kSecReturnData: true, kSecMatchLimit: kSecMatchLimitOne]) { $1 }
    guard SecItemCopyMatching(asked as CFDictionary, &found) == errSecSuccess else { return nil }
    return found as? Data
  }

  static func put(_ name: String, _ data: Data?) {
    SecItemDelete(item(name) as CFDictionary)
    guard let data else { return }
    let kept = item(name).merging([
      kSecValueData: data, kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
    ]) { $1 }
    SecItemAdd(kept as CFDictionary, nil)
  }
}
