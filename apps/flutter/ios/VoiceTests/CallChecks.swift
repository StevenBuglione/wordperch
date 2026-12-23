import AVFoundation

typealias FlutterResult = (Any?) -> Void
protocol FlutterBinaryMessenger {}
let FlutterMethodNotImplemented = "not implemented"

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
    let delay = checks.usualDelay()
    let changes = checks.endingCallsAsAudioChanges(after: delay, seconds: 25)
    let steady = checks.changesInAnUndisturbedCall()
    guard changes > 20, steady < 4 else {
      print("Voice checks failed: \(changes) changes while ending calls, \(steady) in one call")
      exit(1)
    }
    print("Voice checks passed: \(checks.id) calls, \(changes) audio changes, \(steady) in an undisturbed call")
    exit(0)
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
