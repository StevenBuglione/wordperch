import AVFoundation

typealias FlutterResult = (Any?) -> Void
protocol FlutterBinaryMessenger {}
let FlutterMethodNotImplemented = "not implemented"

struct FlutterError {
  let code: String
  let message: String?
  let details: Any?
}

final class PlaybackGap {
  static let shared = PlaybackGap()
  private(set) var closed = 0
  func open() {}
  func close() { closed += 1 }
}

struct NoMessenger: FlutterBinaryMessenger {}

struct FlutterMethodCall {
  let method: String
  let arguments: Any?
}

final class FlutterStandardTypedData {
  let data: Data
  init(bytes: Data) { data = bytes }
}

final class FlutterMethodChannel {
  static var opened: FlutterMethodChannel?
  private var handler: ((FlutterMethodCall, @escaping FlutterResult) -> Void)?
  init(name: String, binaryMessenger: FlutterBinaryMessenger) { Self.opened = self }
  func setMethodCallHandler(_ handler: @escaping (FlutterMethodCall, @escaping FlutterResult) -> Void) {
    self.handler = handler
  }
  func invokeMethod(_ name: String, arguments: Any?) {}
  func call(_ method: String, _ arguments: [String: Any] = [:], _ reply: @escaping FlutterResult = { _ in }) {
    handler?(FlutterMethodCall(method: method, arguments: arguments), reply)
  }
}

func askedAndGranted(_ answer: @escaping (Bool) -> Void) {
  DispatchQueue.global().async { answer(true) }
}

@main
final class CallChecks {
  private let bridge = VoiceBridge(NoMessenger())
  private let app = FlutterMethodChannel.opened!
  private let lock = NSLock()
  private var announced: [Date] = []
  private var id = 0

  static func main() {
    let checks = CallChecks()
    NotificationCenter.default.addObserver(
      forName: .AVAudioEngineConfigurationChange, object: nil, queue: nil
    ) { _ in checks.lock.withLock { checks.announced.append(Date()) } }
    checks.onlyEverydayVoicesAreOffered()
    checks.speechLeavesInShortPieces()
    let delay = checks.usualDelay()
    checks.callSoundsAreWhole()
    checks.aStoppedEngineOutlivesItsAnnouncements()
    let changes = checks.endingCallsAsAudioChanges(after: delay, seconds: 25)
    let steady = checks.changesInAnUndisturbedCall()
    guard changes > 20, steady < 4 else {
      print("Voice checks failed: \(changes) changes while ending calls, \(steady) in one call")
      exit(1)
    }
    print("Voice checks passed: \(checks.id) calls, \(changes) audio changes, \(steady) in an undisturbed call")
    exit(0)
  }

  private func fail(_ words: String) -> Never {
    print("Voice checks failed: \(words)")
    exit(1)
  }

  private func onlyEverydayVoicesAreOffered() {
    let speech = SpeechBridge(NoMessenger())
    let app = FlutterMethodChannel.opened!
    var offered: [String] = []
    app.call("voices") { offered = ($0 as? [[String: String]] ?? []).compactMap { $0["id"] } }
    guard offered.isEmpty else { fail("the voices are looked up on the main thread") }
    let asked = Date()
    while offered.isEmpty, Date() < asked + 240 { wait(0.01) }
    guard !offered.isEmpty else { fail("no voice was offered in 240 s") }
    let waited = Date().timeIntervalSince(asked)
    let language = Locale.current.languageCode ?? "en"
    let installed = AVSpeechSynthesisVoice.speechVoices().filter { $0.language.hasPrefix(language) }
    let jokes = installed.filter { $0.voiceTraits.contains(.isNoveltyVoice) }.map(\.identifier)
    guard Set(offered) == Set(installed.map(\.identifier)).subtracting(jokes) else {
      fail("\(offered.count) voices offered, of \(installed.count) installed with \(jokes.count) joke voices")
    }
    speechEndedAtOnceStaysSilent(app)
    withExtendedLifetime(speech) {}
    print("Reading voices: \(offered.count) offered, \(jokes.count) joke voices left out, answered after \(String(format: "%.1f", waited)) s")
  }

  private func speechEndedAtOnceStaysSilent(_ app: FlutterMethodChannel) {
    let before = PlaybackGap.shared.closed
    var answers: [Any?] = []
    for turn in 1...20 {
      app.call("speak", ["turn": turn, "text": "Never heard", "rate": NSNumber(value: 1)]) { answers.append($0) }
      app.call("stop")
    }
    app.call("speak", ["turn": 21, "text": "Never heard", "rate": NSNumber(value: 1), "local": true, "voice": "none"]) {
      answers.append($0)
    }
    let late = Date() + 60
    while answers.count < 21, Date() < late { wait(0.01) }
    guard answers.count == 21, answers.dropLast().allSatisfy({ $0 == nil }),
          (answers.last as? FlutterError)?.code == "missing_voice" else { fail("speech answered \(answers)") }
    guard PlaybackGap.shared.closed == before else { fail("speech that was stopped at once began") }
    print("Reading voices: speech stopped at once never began, 20 times")
  }

  private func speechLeavesInShortPieces() {
    let format = AVAudioFormat(standardFormatWithSampleRate: 48_000, channels: 1)!
    let slice = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 480)!
    slice.frameLength = 480
    var pieces: [(milliseconds: Double, late: Double)] = []
    var fed = Date()
    let ear = Ear(format, WireVoice(rate: 24_000)) { bytes in
      self.lock.withLock { pieces.append((Double(bytes.count) / 48, Date().timeIntervalSince(fed) * 1000)) }
    }!
    let begun = Date()
    for i in 0..<100 {
      for frame in 0..<480 { slice.floatChannelData![0][frame] = Float(sin(Double(i * 480 + frame) * 0.0576)) * 0.5 }
      block(until: begun + Double(i + 1) * 0.01)
      lock.withLock { fed = Date() }
      ear.take(slice.audioBufferList, 480)
    }
    wait(0.1)
    let total = pieces.map(\.milliseconds).reduce(0, +)
    let longest = pieces.map(\.milliseconds).max() ?? 0
    let late = pieces.map(\.late).sorted()
    print("Speech pieces: \(pieces.count) in 1 s, longest \(Int(longest)) ms, \(Int(total)) ms in all, "
      + "ready \(String(format: "%.2f", late[late.count / 2])) ms after the last sample")
    guard longest < 45, total > 975, total < 1001 else { fail("speech pieces") }
  }

  private func callSoundsAreWhole() {
    let long = 9_600
    let tone = (0..<long).flatMap { i -> [UInt8] in
      let sample = Int16(sin(Double(i) * 0.13) * 8_000)
      return [UInt8(truncatingIfNeeded: sample), UInt8(truncatingIfNeeded: sample >> 8)]
    }
    for _ in 0..<5 {
      _ = startCall()
      let engine = bridge.engine!
      let mixed = engine.mainMixerNode.outputFormat(forBus: 0).sampleRate
      var heard: [Float] = []
      engine.mainMixerNode.installTap(onBus: 0, bufferSize: 4_800, format: nil) { [lock] buffer, _ in
        let samples = UnsafeBufferPointer(start: buffer.floatChannelData![0], count: Int(buffer.frameLength))
        lock.withLock { heard.append(contentsOf: samples) }
      }
      app.call("play", ["id": id, "pcm": FlutterStandardTypedData(bytes: Data(tone)), "whole": true])
      wait(1.2)
      app.call("release")
      let sound = lock.withLock { heard }
      let first = sound.firstIndex { abs($0) > 0.002 } ?? 0
      let last = sound.lastIndex { abs($0) > 0.002 } ?? 0
      let milliseconds = Double(last - first) * 1000 / mixed
      print("Call sound: \(Int(milliseconds)) of 400 ms without a break")
      guard abs(milliseconds - 400) < 12 else { fail("a call sound was cut") }
      wait(0.05)
    }
  }

  private func aStoppedEngineOutlivesItsAnnouncements() {
    _ = startCall()
    weak var stopped = autoreleasepool { bridge.engine }
    autoreleasepool { app.call("release") }
    wait(0.5)
    guard stopped != nil else { fail("a stopped engine was gone while its last change could still be announced") }
    wait(1)
    guard stopped == nil else { fail("a stopped engine was never let go") }
    print("Stopped engine: kept for its last announcement, then let go")
  }

  private func wait(_ seconds: Double) { RunLoop.main.run(until: Date() + seconds) }

  private func block(until time: Date) { while Date() < time { usleep(100) } }

  private func startCall() -> Date {
    id += 1
    var opened: Any?
    app.call("hear", ["id": id]) { opened = $0 }
    while opened == nil { wait(0.0005) }
    guard opened as? Bool == true else {
      print("Voice checks failed: the microphone answered \(opened ?? "nothing")")
      exit(1)
    }
    return Date()
  }

  private func usualDelay() -> Double {
    let delays = (0..<5).map { _ -> Double in
      lock.withLock { announced = [] }
      let start = startCall()
      while Date() < start + 0.6, lock.withLock({ announced.isEmpty }) { usleep(100) }
      let first = lock.withLock { announced.first } ?? start
      app.call("release")
      wait(0.03)
      return first.timeIntervalSince(start)
    }
    return delays.sorted()[2]
  }

  private func endingCallsAsAudioChanges(after delay: Double, seconds: Double) -> Int {
    lock.withLock { announced = [] }
    let sound = FlutterStandardTypedData(bytes: Data(count: 14_400))
    let end = Date() + seconds
    while Date() < end {
      block(until: startCall() + max(0, delay + Double.random(in: -0.012...0.004)))
      app.call(id.isMultiple(of: 2) ? "release" : "stopHearing")
      wait(0.002)
      if id.isMultiple(of: 4) {
        app.call("play", ["id": id, "pcm": sound])
        wait(0.15)
      }
      app.call("release")
      wait(0.001)
    }
    return lock.withLock { announced.count }
  }

  private func changesInAnUndisturbedCall() -> Int {
    lock.withLock { announced = [] }
    _ = startCall()
    wait(1.5)
    app.call("release")
    return lock.withLock { announced.count }
  }
}
