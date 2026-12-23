import AVFoundation
import Flutter
import UIKit

final class VoiceBridge {
  private typealias SessionSettings = (
    category: AVAudioSession.Category, mode: AVAudioSession.Mode, options: AVAudioSession.CategoryOptions
  )
  private static let rate = 24000.0
  private let events: FlutterMethodChannel
  private var engine: AVAudioEngine?
  private var player: AVAudioPlayerNode?
  private var tapped = false
  private var window: Int?
  private var currentBuffer: Int?
  private var waiting: [(turn: Int, frames: AVAudioPCMBuffer)] = []
  private var headStarted: AVAudioFramePosition = 0
  private var turn = 0
  private var before: SessionSettings?

  init(_ messenger: FlutterBinaryMessenger) {
    events = FlutterMethodChannel(name: "wordperch/voice", binaryMessenger: messenger)
    events.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(FlutterMethodNotImplemented); return }
      let args = call.arguments as? [String: Any]
      switch call.method {
      case "hear":
        guard let id = args?["id"] as? Int else { reply(false); return }
        self.hear(id, reply)
        return
      case "stopHearing": self.stopHearing()
      case "play":
        guard let id = args?["id"] as? Int, let data = args?["pcm"] as? FlutterStandardTypedData else {
          reply(FlutterMethodNotImplemented)
          return
        }
        self.play(id, data.data)
        reply(Self.delay())
        return
      case "silence": self.silence()
      case "release": self.stop()
      default: reply(FlutterMethodNotImplemented); return
      }
      reply(nil)
    }
    let center = NotificationCenter.default
    center.addObserver(self, selector: #selector(stop),
        name: UIApplication.didEnterBackgroundNotification, object: nil)
    center.addObserver(self, selector: #selector(interrupted),
        name: AVAudioSession.interruptionNotification, object: nil)
    center.addObserver(self, selector: #selector(audioReset),
        name: AVAudioSession.mediaServicesWereResetNotification, object: nil)
    center.addObserver(self, selector: #selector(devicesChanged),
        name: .AVAudioEngineConfigurationChange, object: nil)
    center.addObserver(self, selector: #selector(moved),
        name: AVAudioSession.routeChangeNotification, object: nil)
  }

  private func hear(_ id: Int, _ reply: @escaping FlutterResult) {
    window = id
    AVAudioApplication.requestRecordPermission { [weak self] granted in
      DispatchQueue.main.async {
        guard let self, self.window == id else { reply(false); return }
        guard granted else { self.window = nil; reply(false); return }
        do {
          try self.assemble()
          reply(true)
        } catch {
          self.window = nil
          self.reassemble()
          reply(false)
        }
      }
    }
  }

  private func stopHearing() {
    window = nil
    guard tapped else { return }
    reassemble()
  }

  private func reassemble() {
    if window == nil, waiting.isEmpty {
      dismantle()
      restoreSession()
      return
    }
    do { try assemble() } catch { fail() }
  }

  private func assemble() throws {
    keepWhatIsUnplayed()
    dismantle()
    let session = AVAudioSession.sharedInstance()
    if before == nil { before = (session.category, session.mode, session.categoryOptions) }
    let listening = window
    if listening != nil {
      try session.setCategory(
        .playAndRecord,
        mode: .voiceChat,
        options: [.defaultToSpeaker, .allowBluetooth, .allowBluetoothA2DP]
      )
    } else {
      try session.setCategory(.playback, mode: .spokenAudio)
    }
    try session.setActive(true)
    let engine = AVAudioEngine()
    if listening != nil { try engine.inputNode.setVoiceProcessingEnabled(true) }
    let player = AVAudioPlayerNode()
    engine.attach(player)
    engine.connect(player, to: engine.mainMixerNode,
        format: AVAudioFormat(standardFormatWithSampleRate: Self.rate, channels: 1))
    self.engine = engine
    self.player = player
    if let listening { try listen(engine.inputNode, listening) }
    engine.prepare()
    try engine.start()
    headStarted = 0
    let kept = waiting
    waiting = []
    kept.forEach { schedule($0.frames) }
  }

  private func listen(_ mic: AVAudioInputNode, _ id: Int) throws {
    let from = mic.outputFormat(forBus: 0)
    guard from.sampleRate > 0, from.channelCount > 0,
          let wire = AVAudioFormat(
            commonFormat: .pcmFormatInt16, sampleRate: Self.rate, channels: 1, interleaved: true),
          let converter = AVAudioConverter(from: from, to: wire) else {
      throw CocoaError(.featureUnsupported)
    }
    tapped = true
    mic.installTap(onBus: 0, bufferSize: AVAudioFrameCount(from.sampleRate / 10), format: from) {
      [weak self] samples, _ in
      let capacity = AVAudioFrameCount(Double(samples.frameLength) * Self.rate / from.sampleRate) + 16
      guard let pcm = AVAudioPCMBuffer(pcmFormat: wire, frameCapacity: capacity) else { return }
      var given = false
      _ = converter.convert(to: pcm, error: nil) { _, status in
        if given { status.pointee = .noDataNow; return nil }
        given = true
        status.pointee = .haveData
        return samples
      }
      guard pcm.frameLength > 0, let raw = pcm.int16ChannelData?[0] else { return }
      let bytes = Data(bytes: raw, count: Int(pcm.frameLength) * 2)
      DispatchQueue.main.async {
        guard let self, self.window == id else { return }
        self.events.invokeMethod("chunk", arguments: ["id": id, "pcm": FlutterStandardTypedData(bytes: bytes)])
      }
    }
  }

  private func dismantle() {
    turn += 1
    if tapped { engine?.inputNode.removeTap(onBus: 0) }
    tapped = false
    player?.stop()
    player = nil
    engine?.stop()
    engine = nil
  }

  private func play(_ id: Int, _ pcm: Data) {
    currentBuffer = id
    guard let frames = Self.frames(pcm) else { drained(id); return }
    do {
      if engine?.isRunning != true { try assemble() }
      schedule(frames)
    } catch {
      fail()
    }
  }

  private static func delay() -> Int {
    let session = AVAudioSession.sharedInstance()
    return Int((session.outputLatency + session.ioBufferDuration) * 1000)
  }

  private static func frames(_ pcm: Data) -> AVAudioPCMBuffer? {
    let count = AVAudioFrameCount(pcm.count / 2)
    guard count > 0,
          let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1),
          let frames = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: count),
          let floats = frames.floatChannelData?[0] else { return nil }
    frames.frameLength = count
    pcm.withUnsafeBytes { raw in
      for i in 0..<Int(count) {
        let sample = Int16(littleEndian: raw.loadUnaligned(fromByteOffset: i * 2, as: Int16.self))
        floats[i] = Float(sample) / 32768
      }
    }
    return frames
  }

  private func schedule(_ frames: AVAudioPCMBuffer) {
    guard let player else { return }
    if waiting.isEmpty { headStarted = position() }
    let mine = turn
    waiting.append((mine, frames))
    player.scheduleBuffer(frames, completionCallbackType: .dataPlayedBack) { [weak self] _ in
      DispatchQueue.main.async { self?.played(mine) }
    }
    if !player.isPlaying { player.play() }
  }

  private func played(_ mine: Int) {
    guard mine == turn, !waiting.isEmpty else { return }
    waiting.removeFirst()
    headStarted = position()
    if waiting.isEmpty, let id = currentBuffer { drained(id) }
  }

  private func position() -> AVAudioFramePosition {
    guard let player, let rendered = player.lastRenderTime, rendered.isSampleTimeValid,
          let time = player.playerTime(forNodeTime: rendered) else { return 0 }
    return max(0, time.sampleTime)
  }

  private func keepWhatIsUnplayed() {
    guard let head = waiting.first?.frames else { return }
    let heard = min(AVAudioFramePosition(head.frameLength), max(0, position() - headStarted))
    guard heard > 0 else { return }
    waiting.removeFirst()
    let left = head.frameLength - AVAudioFrameCount(heard)
    guard left > 0,
          let rest = AVAudioPCMBuffer(pcmFormat: head.format, frameCapacity: left),
          let from = head.floatChannelData?[0], let to = rest.floatChannelData?[0] else { return }
    rest.frameLength = left
    to.update(from: from + Int(heard), count: Int(left))
    waiting.insert((turn, rest), at: 0)
  }

  private func drained(_ id: Int) {
    guard id == currentBuffer else { return }
    currentBuffer = nil
    events.invokeMethod("drained", arguments: ["id": id])
  }

  private func silence() {
    currentBuffer = nil
    waiting = []
    turn += 1
    player?.stop()
    headStarted = 0
    if window == nil { reassemble() }
  }

  private func fail() {
    let (heard, playing) = (window, currentBuffer)
    stop()
    if let heard { events.invokeMethod("lost", arguments: ["id": heard]) }
    if let playing { events.invokeMethod("drained", arguments: ["id": playing]) }
  }

  @objc private func interrupted(_ notice: Notification) {
    let kind = (notice.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt)
      .flatMap(AVAudioSession.InterruptionType.init)
    guard kind == .began else { return }
    DispatchQueue.main.async { [weak self] in
      guard let self, self.engine != nil else { return }
      self.fail()
    }
  }

  @objc private func audioReset() {
    DispatchQueue.main.async { [weak self] in
      guard let self, self.engine != nil else { return }
      self.fail()
    }
  }

  @objc private func moved(_ notice: Notification) {
    let reason = (notice.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt)
      .flatMap(AVAudioSession.RouteChangeReason.init)
    guard reason == .newDeviceAvailable || reason == .oldDeviceUnavailable else { return }
    DispatchQueue.main.async { [weak self] in
      guard let self, self.engine != nil else { return }
      self.events.invokeMethod("moved", arguments: nil)
    }
  }

  @objc private func devicesChanged(_ notice: Notification) {
    let changed = notice.object as? AVAudioEngine
    DispatchQueue.main.async { [weak self] in
      guard let self, let engine = self.engine, engine === changed, !engine.isRunning else { return }
      self.reassemble()
    }
  }

  private func restoreSession() {
    guard let settings = before else { return }
    before = nil
    let session = AVAudioSession.sharedInstance()
    try? session.setActive(false, options: .notifyOthersOnDeactivation)
    try? session.setCategory(settings.category, mode: settings.mode, options: settings.options)
  }

  @objc private func stop() {
    window = nil
    currentBuffer = nil
    waiting = []
    dismantle()
    restoreSession()
  }

  deinit {
    NotificationCenter.default.removeObserver(self)
    stop()
  }
}
