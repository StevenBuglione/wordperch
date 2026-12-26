import Foundation

struct SoundAnswer: Codable, Equatable {
  let status: Int
  let code: String?
  let tag: String?
  let stored: Bool
}

struct SoundOrder: Codable, Equatable {
  let key: String
  let owner: String
  let recording: String
  let part: Int
  let address: URL
  let bytes: Int64
  let tag: String?
  var metered: Bool
  var from: Int64 = 0
  var tries = 0
  var answer: SoundAnswer?

  func same(as other: SoundOrder) -> Bool {
    owner == other.owner && recording == other.recording && part == other.part
      && address == other.address && bytes == other.bytes && tag == other.tag
  }
}

struct SoundReply {
  let status: Int
  let tag: String?
  let host: String?
  let code: String?
  let start: Int64?
}

enum SoundVerdict: Equatable {
  case answer(SoundAnswer), later, again
}

struct SoundShelf {
  static let handed = 10, atOnce = 2
  private static let step = 1024 * 1024
  let folder: URL
  let list: URL
  var orders: [SoundOrder]

  init(_ support: URL) {
    folder = support.appendingPathComponent("recordings", isDirectory: true)
    list = support.appendingPathComponent("recording-orders.json")
    orders = (try? JSONDecoder().decode([SoundOrder].self, from: Data(contentsOf: list))) ?? []
  }

  static func allowed(_ name: String) -> Bool {
    name.range(of: "^[a-zA-Z0-9_-]{1,186}$", options: .regularExpression) != nil
  }

  func save() {
    guard !orders.isEmpty else {
      try? FileManager.default.removeItem(at: list)
      return
    }
    guard let data = try? JSONEncoder().encode(orders) else { return }
    try? data.write(to: list, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    var values = URLResourceValues()
    values.isExcludedFromBackup = true
    var file = list
    try? file.setResourceValues(values)
  }

  func file(_ order: SoundOrder) -> URL {
    folder.appendingPathComponent(order.recording, isDirectory: true).appendingPathComponent("\(order.part)")
  }

  func size(_ file: URL) -> Int64 {
    let facts = try? FileManager.default.attributesOfItem(atPath: file.path)
    return (facts?[.size] as? NSNumber)?.int64Value ?? 0
  }

  func have(_ recording: String) -> Int64 {
    let place = folder.appendingPathComponent(recording, isDirectory: true)
    let names = (try? FileManager.default.contentsOfDirectory(atPath: place.path)) ?? []
    return names.filter { Int($0) != nil }.reduce(0) { $0 + size(place.appendingPathComponent($1)) }
  }

  var next: [SoundOrder] {
    let open = orders.filter { $0.answer == nil }
    return Array((open.filter(\.metered) + open.filter { !$0.metered }).prefix(Self.handed))
  }

  mutating func add(_ new: [SoundOrder]) -> (dropped: [String], renewed: [String]) {
    var dropped: [String] = [], renewed: [String] = []
    for order in new {
      if let at = orders.firstIndex(where: {
        $0.owner == order.owner && $0.recording == order.recording && $0.part == order.part
      }) {
        if orders[at].answer == nil, orders[at].same(as: order) {
          if orders[at].metered != order.metered || orders[at].tries > 0 { renewed.append(orders[at].key) }
          orders[at].metered = order.metered
          orders[at].tries = 0
          continue
        }
        dropped.append(orders[at].key)
        orders.remove(at: at)
      }
      orders.append(order)
    }
    save()
    return (dropped, renewed)
  }

  mutating func drop(_ gone: (SoundOrder) -> Bool) -> [String] {
    let keys = orders.filter(gone).map(\.key)
    guard !keys.isEmpty else { return [] }
    orders.removeAll(where: gone)
    save()
    return keys
  }

  mutating func answer(_ key: String, _ answer: SoundAnswer) -> [String] {
    guard let at = orders.firstIndex(where: { $0.key == key }) else { return [] }
    orders[at].answer = answer
    var others: [String] = []
    if !answer.stored {
      for other in orders.indices where orders[other].answer == nil && orders[other].owner == orders[at].owner
        && orders[other].recording == orders[at].recording {
        orders[other].answer = answer
        others.append(orders[other].key)
      }
    }
    save()
    return others
  }

  mutating func later(_ key: String) {
    guard let at = orders.firstIndex(where: { $0.key == key }) else { return }
    orders[at].tries += 1
    save()
  }

  static func rest(_ tries: Int) -> TimeInterval {
    tries == 0 ? 0 : min(900, 15 * pow(2, Double(min(tries, 10))))
  }

  mutating func take(_ owner: String) -> [SoundOrder] {
    let answered = orders.filter { $0.owner == owner && $0.answer != nil }
    _ = drop { $0.owner == owner && $0.answer != nil }
    return answered
  }

  mutating func begin(_ key: String) -> SoundOrder? {
    guard let at = orders.firstIndex(where: { $0.key == key }) else { return nil }
    let place = file(orders[at])
    var from = size(place)
    if from == orders[at].bytes {
      _ = answer(key, SoundAnswer(status: 200, code: nil, tag: orders[at].tag, stored: true))
      return nil
    }
    if from > orders[at].bytes || (from > 0 && orders[at].tag == nil) {
      try? FileManager.default.removeItem(at: place)
      from = 0
    }
    if from != orders[at].from {
      orders[at].from = from
      save()
    }
    return orders[at]
  }

  static func belongs(_ order: SoundOrder, reader: String?, kept: String?) -> Bool {
    guard reader == order.owner, let kept,
          let rows = try? JSONSerialization.jsonObject(with: Data(kept.utf8)) as? [[String: Any]]
    else { return false }
    return rows.contains {
      $0["owner"] as? String == order.owner && $0["recording"] as? String == order.recording
    }
  }

  func store(_ got: URL, _ order: SoundOrder, _ reply: SoundReply) -> SoundVerdict {
    func refuse(_ code: String?) -> SoundVerdict {
      .answer(SoundAnswer(status: reply.status, code: code, tag: reply.tag, stored: false))
    }
    if reply.status == 0 || reply.status == 429 || reply.status >= 500 { return .later }
    if reply.status == 416 { return refuse("changed") }
    guard reply.status == 200 || reply.status == 206 else { return refuse(reply.code) }
    guard reply.host == order.address.host, let tag = reply.tag else { return .later }
    guard order.tag == nil || order.tag == tag else { return refuse("changed") }
    let place = file(order), files = FileManager.default, came = size(got)
    let whole = came == order.bytes && (reply.status == 200 || order.from == 0)
    let rest = order.from > 0 && reply.status == 206 && reply.start == order.from
      && came == order.bytes - order.from && size(place) == order.from
    guard whole || rest else { return order.from > 0 ? .again : refuse("changed") }
    do {
      try files.createDirectory(at: place.deletingLastPathComponent(), withIntermediateDirectories: true)
      if whole {
        if files.fileExists(atPath: place.path) { try files.removeItem(at: place) }
        try files.moveItem(at: got, to: place)
      } else {
        try append(got, to: place, from: order.from)
      }
    } catch {
      return .answer(SoundAnswer(status: 0, code: "room", tag: nil, stored: false))
    }
    return .answer(SoundAnswer(status: reply.status, code: nil, tag: tag, stored: true))
  }

  private func append(_ got: URL, to place: URL, from: Int64) throws {
    let read = try FileHandle(forReadingFrom: got), write = try FileHandle(forWritingTo: place)
    defer {
      try? read.close()
      try? write.close()
    }
    do {
      try write.seekToEnd()
      while let piece = try read.read(upToCount: Self.step), !piece.isEmpty {
        try write.write(contentsOf: piece)
      }
      try write.synchronize()
    } catch {
      try? write.truncate(atOffset: UInt64(from))
      throw error
    }
  }
}
