import AVFoundation
import MediaPlayer

@_cdecl("wordperch_music_simulator")
public func startMusicSimulator() -> UnsafeMutablePointer<CChar>? {
  let told = ProcessInfo.processInfo.environment
  let desk = URL(fileURLWithPath: NSHomeDirectory())
    .appendingPathComponent("tmp/music-check-\(told["WORDPERCH_CHECK_RUN"] ?? "")")
  try? FileManager.default.createDirectory(at: desk, withIntermediateDirectories: true)
  Task { @MainActor in await MusicSimulator(desk).run() }
  let facts = [
    "desk": desk.path, "server": told["WORDPERCH_CHECK_SERVER"], "book": told["WORDPERCH_CHECK_BOOK"],
    "cookies": told["WORDPERCH_CHECK_COOKIES"],
  ].compactMapValues { $0 }
  return (try? JSONEncoder().encode(facts)).flatMap { strdup(String(decoding: $0, as: UTF8.self)) }
}

private struct Broken: Error { let what: String }

@MainActor
private final class MusicSimulator {
  private static let players = NSHashTable<AVPlayer>.weakObjects()
  private static var closings = 0

  private let desk: URL
  private let session = AVAudioSession.sharedInstance()
  private let remote = MPRemoteCommandCenter.shared()
  private var info: [String: Any] { MPNowPlayingInfoCenter.default().nowPlayingInfo ?? [:] }
  private var title: String? { info[MPMediaItemPropertyTitle] as? String }
  private var pace: Double? { info[MPNowPlayingInfoPropertyPlaybackRate] as? Double }
  private var loaded: AVPlayer? { Self.players.allObjects.first { $0.currentItem != nil } }
  private var seconds: Double { loaded?.currentTime().seconds ?? -1 }
  private var sounding: Bool { loaded?.timeControlStatus == .playing }

  init(_ desk: URL) {
    self.desk = desk
  }

  private static func watchVolume() {
    typealias Setter = @convention(c) (AVPlayer, Selector, Float) -> Void
    let name = #selector(setter: AVPlayer.volume)
    guard let method = class_getInstanceMethod(AVPlayer.self, name) else { return }
    let original = unsafeBitCast(method_getImplementation(method), to: Setter.self)
    let watching: @convention(block) (AVPlayer, Float) -> Void = { player, level in
      players.add(player)
      original(player, name, level)
    }
    method_setImplementation(method, imp_implementationWithBlock(watching))
  }

  private static func watchClosing() {
    typealias Setter = @convention(c) (AnyObject, Selector, Bool, UInt, UnsafeMutableRawPointer?) -> Bool
    let name = NSSelectorFromString("setActive:withOptions:error:")
    guard let method = class_getInstanceMethod(object_getClass(AVAudioSession.sharedInstance()), name) else { return }
    let original = unsafeBitCast(method_getImplementation(method), to: Setter.self)
    let watching: @convention(block) (AnyObject, Bool, UInt, UnsafeMutableRawPointer?) -> Bool = {
      session, active, options, error in
      if !active { closings += 1 }
      return original(session, name, active, options, error)
    }
    method_setImplementation(method, imp_implementationWithBlock(watching))
  }

  func run() async {
    Self.watchVolume()
    Self.watchClosing()
    do {
      try await check()
      print("music-check: all passed")
      exit(0)
    } catch {
      print("music-check: failed: \((error as? Broken)?.what ?? "\(error)")")
      exit(1)
    }
  }

  private func wait(_ time: Double) async {
    try? await Task.sleep(for: .seconds(time))
  }

  private func expect(_ met: Bool, _ what: String) throws {
    guard !met else { return }
    let doing = (try? String(contentsOf: desk.appendingPathComponent("doing"), encoding: .utf8)) ?? "nothing"
    throw Broken(what: "\(what): app \(doing), \(seconds) s, volume \(loaded?.volume ?? -1), \(info)")
  }

  private func until(_ what: String, within time: Double = 15, _ met: () -> Bool) async throws {
    let end = Date(timeIntervalSinceNow: time)
    while !met() {
      if let trouble = try? String(contentsOf: desk.appendingPathComponent("failed"), encoding: .utf8) {
        throw Broken(what: trouble)
      }
      try expect(Date() < end, what)
      await wait(0.05)
    }
  }

  private func step(_ name: String, _ check: (_ title: String?, _ level: Float) async throws -> Void) async throws {
    let note = desk.appendingPathComponent("\(name).json")
    try await until("step \(name)", within: 60) { FileManager.default.fileExists(atPath: note.path) }
    let facts = try JSONSerialization.jsonObject(with: Data(contentsOf: note)) as? [String: Any]
    try await check(facts?["title"] as? String, (facts?["level"] as? NSNumber)?.floatValue ?? -1)
    print("music-check: \(name) passed")
    try Data().write(to: desk.appendingPathComponent("\(name).ok"))
  }

  private func plays(_ track: String?, _ level: Float) async throws {
    try await until("music at its volume") { sounding && abs((loaded?.volume ?? -1) - level) < 0.001 }
    let before = seconds
    try await until("moving music") { seconds > before + 0.5 }
    try expect(session.category == .playback, "playback session")
    try await until("lock screen title") { title == track && pace == 1 }
    try expect(abs((info[MPMediaItemPropertyPlaybackDuration] as? Double ?? 0) - 60) < 0.5, "length on the lock screen")
    try expect(remote.nextTrackCommand.isEnabled, "next on the lock screen")
  }

  private func rests() async throws {
    try await until("resting music") { loaded?.rate == 0 }
    let before = seconds
    await wait(0.7)
    try expect(abs(seconds - before) < 0.01, "music that stays at its place")
  }

  private func interrupt(_ kind: AVAudioSession.InterruptionType, _ options: AVAudioSession.InterruptionOptions = []) {
    NotificationCenter.default.post(name: AVAudioSession.interruptionNotification, object: session, userInfo: [
      AVAudioSessionInterruptionTypeKey: kind.rawValue, AVAudioSessionInterruptionOptionKey: options.rawValue,
    ])
  }

  private func check() async throws {
    var place = 0.0
    var full: Float = 0
    try await step("playing") { title, level in
      try await plays(title, level)
      full = level
    }
    try await step("paused") { track, _ in
      try await rests()
      place = seconds
      try await until("paused lock screen") { title == track && pace == 0 }
      let shown = info[MPNowPlayingInfoPropertyElapsedPlaybackTime] as? Double ?? -1
      try expect(abs(shown - place) < 1, "place on the lock screen")
    }
    try await step("resumed") { title, level in
      try await plays(title, level)
      try expect(seconds > place && seconds < place + 10, "music from where it stopped")
    }
    try await step("next") { title, level in
      try await plays(title, level)
      try expect(seconds < 10, "a track from its start")
    }
    Self.closings = 0
    try await step("listening") { _, level in
      try expect(level < full / 4, "a low volume")
      try await until("lowered music") { sounding && abs((loaded?.volume ?? -1) - level) < 0.001 }
      let before = seconds
      try await until("moving music") { seconds > before + 0.5 }
      try expect(title == "A chapter", "the book on the lock screen")
    }
    try await step("listened") { _, level in
      try expect(level == full, "the volume of before")
      try await until("music at its volume again") { abs((loaded?.volume ?? -1) - level) < 0.001 }
    }
    try await step("closed-listen") { title, level in try await plays(title, level) }
    try expect(Self.closings == 0, "a session left open")
    try await step("interruption") { title, level in
      interrupt(.began)
      try await rests()
      interrupt(.ended, .shouldResume)
      try await plays(title, level)
    }
    try await step("call") { _, _ in
      try await until("call") { VoiceBridge.inUse }
      try await rests()
      try expect(session.mode == .spokenAudio, "the session of the call")
    }
    try await step("after-call") { title, level in
      try expect(!VoiceBridge.inUse, "no call")
      try await plays(title, level)
    }
    try await step("second-call") { _, _ in
      try await until("call") { VoiceBridge.inUse }
      try await rests()
      Self.closings = 0
    }
    try await step("left-in-call") { _, _ in
      await wait(1)
      try expect(VoiceBridge.inUse, "a call that goes on")
      try expect(Self.closings == 0, "a session left open")
      try expect(title == nil, "an empty lock screen")
    }
    try await step("hung-up") { _, _ in
      try await until("closed session") { Self.closings == 1 && !VoiceBridge.inUse }
    }
    try await step("again") { title, level in
      try await plays(title, level)
      Self.closings = 0
    }
    try await step("left") { _, _ in
      try await until("closed session") { Self.closings == 1 }
      try expect(title == nil, "an empty lock screen")
      try expect(!remote.nextTrackCommand.isEnabled, "no next on the lock screen")
    }
  }
}
