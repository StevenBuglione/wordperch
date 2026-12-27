import Foundation

@main
struct SoundChecks {
  static let support = FileManager.default.temporaryDirectory.appendingPathComponent("sounds-\(UUID().uuidString)")
  static let address = URL(string: "https://books.example/api/v2/me/audiobooks/ferry/parts/0")!

  static func check(_ held: Bool, _ what: String) {
    guard held else {
      FileHandle.standardError.write(Data("FAILED: \(what)\n".utf8))
      exit(1)
    }
    print("ok: \(what)")
  }

  static func order(_ part: Int = 0, bytes: Int64 = 10, tag: String? = nil, metered: Bool = false,
                    owner: String = "ann", recording: String = "ferry") -> SoundOrder {
    SoundOrder(key: UUID().uuidString, owner: owner, recording: recording, part: part, address: address,
               bytes: bytes, tag: tag, metered: metered)
  }

  static func got(_ text: String) -> URL {
    let file = support.appendingPathComponent(UUID().uuidString)
    try! Data(text.utf8).write(to: file)
    return file
  }

  static func reply(_ status: Int, tag: String? = "\"one\"", host: String? = "books.example",
                    code: String? = nil, start: Int64? = nil) -> SoundReply {
    SoundReply(status: status, tag: tag, host: host, code: code, start: start)
  }

  static func stored(_ verdict: SoundVerdict) -> Bool {
    if case .answer(let answer) = verdict { return answer.stored }
    return false
  }

  static func code(_ verdict: SoundVerdict) -> String? {
    if case .answer(let answer) = verdict, !answer.stored { return answer.code ?? "\(answer.status)" }
    return nil
  }

  static func text(_ shelf: SoundShelf, _ order: SoundOrder) -> String? {
    (try? Data(contentsOf: shelf.file(order))).map { String(decoding: $0, as: UTF8.self) }
  }

  static func main() {
    try! FileManager.default.createDirectory(at: support, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: support) }
    whole()
    continued()
    refused()
    queued()
    owned()
  }

  static func whole() {
    var shelf = SoundShelf(support)
    let one = order()
    _ = shelf.add([one])
    let begun = shelf.begin(one.key)!
    let file = got("0123456789")
    guard case .answer(let answer) = shelf.store(file, begun, reply(200)) else { return check(false, "an answer") }
    check(answer.stored && text(shelf, one) == "0123456789", "a whole file is moved into place")
    check(!FileManager.default.fileExists(atPath: file.path), "and nothing is left behind")
    _ = shelf.answer(one.key, answer)
    check(SoundShelf(support).orders.first?.answer == answer, "its answer survives a restart")
    check(shelf.take("bob").isEmpty && shelf.take("ann").count == 1, "only its reader gets the answer")
    check(shelf.orders.isEmpty && !FileManager.default.fileExists(atPath: shelf.list.path), "and gets it once")
    let again = order()
    _ = shelf.add([again])
    check(shelf.begin(again.key) == nil && shelf.take("ann").first?.answer?.stored == true,
          "a file that is here isn't fetched again")
  }

  static func continued() {
    var shelf = SoundShelf(support)
    let known = order(1, tag: "\"one\""), place = shelf.file(known)
    try! Data("0123".utf8).write(to: place)
    _ = shelf.add([known])
    let begun = shelf.begin(known.key)!
    check(begun.from == 4, "a half-saved file continues where it ends")
    check(code(shelf.store(got("456789"), begun, reply(206, tag: "\"two\"", start: 4))) == "changed",
          "but not with the rest of another file")
    check(shelf.store(got("45678"), begun, reply(206, start: 4)) == .again, "nor with too little")
    check(shelf.store(got("456789"), begun, reply(206, start: 5)) == .again, "nor with the wrong piece")
    check(shelf.store(got("4562345678"), begun, reply(206, start: 3)) == .again,
          "nor with pieces that only add up to the size")
    check(text(shelf, known) == "0123", "and none of them touched the half")
    check(stored(shelf.store(got("456789"), begun, reply(206, start: 4))) && text(shelf, known) == "0123456789",
          "the right rest makes it whole")
    try! Data("0123".utf8).write(to: place)
    check(stored(shelf.store(got("abcdefghij"), shelf.begin(known.key)!, reply(200)))
          && text(shelf, known) == "abcdefghij", "a server that sends all of it replaces the half")
    let unknown = order(2)
    try! Data("0123".utf8).write(to: shelf.file(unknown))
    _ = shelf.add([unknown])
    check(shelf.begin(unknown.key)?.from == 0 && text(shelf, unknown) == nil, "a half without its mark starts over")
    _ = shelf.drop { _ in true }
  }

  static func refused() {
    let shelf = SoundShelf(support), one = order(3)
    for status in [0, 429, 500, 503] {
      check(shelf.store(got("0123456789"), one, reply(status)) == .later, "an answer of \(status) is asked for later")
    }
    for (status, why) in [(401, "signed_out"), (403, "reader_required"), (404, "no_audiobook"), (409, "audiobook_changed")] {
      check(code(shelf.store(got("0123456789"), one, reply(status, code: why))) == why,
            "an answer of \(status) is never a file, even at its size")
    }
    check(shelf.store(got("0123456789"), one, reply(200, host: "portal.example")) == .later, "nor another server's")
    check(shelf.store(got("0123456789"), one, reply(200, tag: nil)) == .later, "nor one without its mark")
    check(code(shelf.store(got("<html>"), one, reply(200))) == "changed", "nor one of another size")
    check(code(shelf.store(got("0123456789"), one, reply(416))) == "changed", "nor a range that isn't there")
    check(text(shelf, one) == nil, "and nothing was written")
  }

  static func queued() {
    var shelf = SoundShelf(support)
    let many = (20..<34).map { order($0, recording: "long") }
    check(shelf.add(many).dropped.isEmpty && shelf.next.map(\.part) == Array(20..<30), "ten files are handed over")
    _ = shelf.answer(many[0].key, SoundAnswer(status: 200, code: nil, tag: "\"one\"", stored: true))
    check(shelf.next.map(\.part) == Array(21..<31), "then the next one")
    _ = shelf.drop { _ in true }
    let files = (4..<9).map { order($0) }
    _ = shelf.add(files)
    _ = shelf.answer(files[0].key, SoundAnswer(status: 200, code: nil, tag: "\"one\"", stored: true))
    let same = shelf.add([order(5)])
    check(same.dropped.isEmpty && same.renewed.isEmpty && shelf.next.first?.key == files[1].key,
          "asking again changes nothing")
    shelf.later(files[1].key)
    check(shelf.orders.first { $0.key == files[1].key }?.tries == 1 && shelf.add([order(5)]).renewed == [files[1].key]
          && shelf.orders.first { $0.key == files[1].key }?.tries == 0, "but ends a wait")
    check(SoundShelf.rest(0) == 0 && SoundShelf.rest(1) == 30 && SoundShelf.rest(99) == 900, "waits grow to a limit")
    let paid = shelf.add([order(7, metered: true)])
    check(paid.renewed == [files[3].key] && shelf.next.map(\.part) == [7, 5, 6, 8] && shelf.next[0].metered,
          "a file that may use mobile data doesn't wait behind one that may not")
    check(shelf.add([order(5, bytes: 11)]).dropped == [files[1].key], "a changed file replaces its order")
    let other = order(0, recording: "quay")
    _ = shelf.add([other])
    let closed = shelf.answer(files[2].key, SoundAnswer(status: 404, code: "no_audiobook", tag: nil, stored: false))
    check(closed.count == 3 && shelf.next.map(\.key) == [other.key], "a refused recording ends its other files only")
    check(shelf.drop { $0.recording == "quay" } == [other.key] && shelf.next.isEmpty, "stopping ends the rest")
    _ = shelf.drop { _ in true }
  }

  static func owned() {
    var shelf = SoundShelf(support)
    let hers = order(owner: "ann")
    let kept = #"[{"owner":"ann","recording":"ferry"},{"owner":"bob","recording":"quay"}]"#
    check(SoundShelf.belongs(hers, reader: "ann", kept: kept), "a file belongs to its reader")
    check(!SoundShelf.belongs(hers, reader: "bob", kept: kept), "not to the next one")
    check(!SoundShelf.belongs(hers, reader: nil, kept: kept), "nor to nobody after signing out")
    check(!SoundShelf.belongs(hers, reader: "ann", kept: nil), "nor once the recording was removed")
    check(!SoundShelf.belongs(order(owner: "bob"), reader: "bob", kept: kept), "nor under a recording of another")
    _ = shelf.add([hers, order(owner: "bob", recording: "quay")])
    check(shelf.drop { $0.owner != "bob" } == [hers.key] && shelf.next.map(\.owner) == ["bob"],
          "another reader ends hers and keeps his own")
    _ = shelf.drop { _ in true }
  }
}
