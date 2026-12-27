import AVFoundation
import Flutter
import UIKit

final class VoiceBridge {
  private typealias SessionSettings = (
    category: AVAudioSession.Category, mode: AVAudioSession.Mode, options: AVAudioSession.CategoryOptions
  )
  private struct Fault: Error { let code: String }
  private static let rate = 24000.0
  private static let mostTries = 4
  private static let silence = 2.0
  private static let slice = 0.01
  private static let steady = Int(rate * 2 * 2)
  private static let unsettled = (opened: 0.25, revived: 0.1)
  private static let lastAnnouncement = 1.0
  private(set) static var inUse = false
  private let events: FlutterMethodChannel
  private var engine: AVAudioEngine?
  private var player: AVAudioPlayerNode?
  private var tapped = false
  private var ear: Ear?
  private var window: Int?
  private var currentBuffer: Int?
  private var waiting: [(turn: Int, frames: AVAudioPCMBuffer)] = []
  private var headStarted: AVAudioFramePosition = 0
  private var turn = 0
  private var before: SessionSettings?
  private var tries = 0
  private var build = 0
  private var heardBytes = 0
  private var settles = DispatchTime.now()
  private var plain = false
  private var tapsOnly = false
  private var recovering = false
  private var revived = false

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
        self.play(id, data.data, whole: args?["whole"] as? Bool == true)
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

  private var allowed: Bool { AVAudioApplication.shared.recordPermission == .granted }
  private var listening: Int? { allowed ? window : nil }

  private func hear(_ id: Int, _ reply: @escaping FlutterResult) {
    window = id
    tries = 0
    recovering = false
    AVAudioApplication.requestRecordPermission { [weak self] granted in
      DispatchQueue.main.async {
        guard let self, self.window == id else { reply("closed"); return }
        guard granted else { self.window = nil; reply("refused"); return }
        self.open(id, reply)
      }
    }
  }

  private func open(_ id: Int, _ reply: @escaping FlutterResult) {
    guard window == id else { reply("closed"); return }
    do {
      try assemble()
      recovering = false
      reply(true)
      expectSound(id)
    } catch {
      dismantle()
      guard let wait = nextTry() else {
        recovering = false
        window = nil
        reassemble()
        reply(Self.code(error))
        return
      }
      recovering = true
      DispatchQueue.main.asyncAfter(deadline: .now() + wait) { [weak self] in
        guard let self else { reply("closed"); return }
        self.open(id, reply)
      }
    }
  }

  private func nextTry() -> Double? {
    tries += 1
    if tries > 1 { plain = true }
    return tries < Self.mostTries ? Double(tries) * 0.2 : nil
  }

  private func recover(_ id: Int, _ fault: String) {
    guard window == id, !recovering else { return }
    guard let wait = nextTry() else { fail(fault); return }
    recovering = true
    DispatchQueue.main.asyncAfter(deadline: .now() + wait) { [weak self] in
      guard let self, self.window == id, self.recovering else { return }
      self.recovering = false
      do {
        try self.assemble()
        self.expectSound(id)
      } catch {
        self.recover(id, Self.code(error))
      }
    }
  }

  private func expectSound(_ id: Int) {
    let mine = build
    DispatchQueue.main.asyncAfter(deadline: .now() + Self.silence) { [weak self] in
      guard let self, self.window == id, self.build == mine, self.heardBytes == 0 else { return }
      if self.ear != nil { self.tapsOnly = true }
      self.recover(id, "silent")
    }
  }

  private static func code(_ error: Error) -> String {
    (error as? Fault)?.code ?? "failed"
  }

  private static func step(_ name: String, _ work: () throws -> Void) throws {
    do { try work() } catch let fault as Fault { throw fault } catch {
      throw Fault(code: "\(name):\((error as NSError).code)")
    }
  }

  private func stopHearing() {
    window = nil
    recovering = false
    guard tapped || ear != nil else { return }
    reassemble()
  }

  private func reassemble() {
    if window == nil, waiting.isEmpty {
      dismantle()
      restoreSession()
      return
    }
    do { try assemble() } catch { fail(Self.code(error)) }
  }

  private func assemble() throws {
    keepWhatIsUnplayed()
    dismantle()
    revived = false
    Self.inUse = true
    let session = AVAudioSession.sharedInstance()
    if before == nil { before = (session.category, session.mode, session.categoryOptions) }
    let listening = listening
    try Self.step("session") { try Self.prepare(session, listens: listening != nil) }
    let engine = AVAudioEngine()
    if listening != nil, !plain {
      try Self.step("process") { try engine.inputNode.setVoiceProcessingEnabled(true) }
    }
    let player = AVAudioPlayerNode()
    engine.attach(player)
    engine.connect(player, to: engine.mainMixerNode,
        format: AVAudioFormat(standardFormatWithSampleRate: Self.rate, channels: 1))
    self.engine = engine
    self.player = player
    try begin(engine)
  }

  private func begin(_ engine: AVAudioEngine) throws {
    build += 1
    heardBytes = 0
    if let listening { try listen(engine, listening) }
    engine.prepare()
    do { try Self.step("start") { try engine.start() } } catch {
      if ear != nil { tapsOnly = true }
      throw error
    }
    settles = .now() + (revived ? Self.unsettled.revived : Self.unsettled.opened)
    if listening != nil { warm(at: settles) }
    headStarted = 0
    let kept = waiting
    waiting = []
    kept.forEach { schedule($0.frames) }
  }

  private func warm(at time: DispatchTime) {
    let mine = build
    DispatchQueue.main.asyncAfter(deadline: time) { [weak self] in
      guard let self, self.build == mine, self.engine?.isRunning == true, let player = self.player,
            !player.isPlaying else { return }
      player.play()
    }
  }

  private func revive(_ engine: AVAudioEngine) -> Bool {
    guard !revived, !recovering else { return false }
    revived = true
    let mixed = engine.mainMixerNode.outputFormat(forBus: 0).sampleRate
    guard mixed > 0, mixed == engine.outputNode.inputFormat(forBus: 0).sampleRate else { return false }
    keepWhatIsUnplayed()
    turn += 1
    player?.stop()
    stopListening(engine)
    do { try begin(engine) } catch { return false }
    if let listening { expectSound(listening) }
    return true
  }

  private static func prepare(_ session: AVAudioSession, listens: Bool) throws {
    let wanted: SessionSettings = listens
      ? (.playAndRecord, .voiceChat, [.defaultToSpeaker, .allowBluetooth, .allowBluetoothA2DP])
      : (.playback, .spokenAudio, [])
    if session.category != wanted.category || session.mode != wanted.mode {
      try session.setCategory(wanted.category, mode: wanted.mode, options: wanted.options)
    }
    if listens { try? session.setPreferredIOBufferDuration(slice) }
    try session.setActive(true)
  }

  private func listen(_ engine: AVAudioEngine, _ id: Int) throws {
    let mic = engine.inputNode
    let found = mic.outputFormat(forBus: 0)
    guard found.sampleRate > 0, found.channelCount > 0 else { throw Fault(code: "input:none") }
    let wire = WireVoice(rate: Self.rate)
    let send = { [weak self] (bytes: Data) in
      DispatchQueue.main.async { self?.heard(id, bytes) }
    }
    if !tapsOnly, let ear = Ear(found, wire, send) {
      engine.attach(ear.node)
      engine.connect(mic, to: ear.node, format: nil)
      self.ear = ear
      return
    }
    tapped = true
    mic.installTap(onBus: 0, bufferSize: AVAudioFrameCount(found.sampleRate / 10), format: nil) { samples, _ in
      wire.bytes(samples).map(send)
    }
  }

  private func stopListening(_ engine: AVAudioEngine) {
    if tapped { engine.inputNode.removeTap(onBus: 0) }
    tapped = false
    if let ear { engine.detach(ear.node) }
    ear = nil
  }

  private func heard(_ id: Int, _ bytes: Data) {
    guard window == id else { return }
    let before = heardBytes
    heardBytes += bytes.count
    if before < Self.steady, heardBytes >= Self.steady { (tries, revived) = (0, false) }
    if plain, !waiting.isEmpty { return }
    events.invokeMethod("chunk", arguments: ["id": id, "pcm": FlutterStandardTypedData(bytes: bytes)])
  }

  private static func outliveItsAnnouncements(_ stopped: AVAudioEngine) {
    DispatchQueue.main.asyncAfter(deadline: .now() + lastAnnouncement) { withExtendedLifetime(stopped) {} }
  }

  private func dismantle() {
    turn += 1
    if tapped { engine?.inputNode.removeTap(onBus: 0) }
    tapped = false
    player?.stop()
    player = nil
    engine?.stop()
    engine.map(Self.outliveItsAnnouncements)
    engine = nil
    ear = nil
  }

  private func play(_ id: Int, _ pcm: Data, whole: Bool) {
    currentBuffer = id
    guard let frames = Self.frames(pcm) else { drained(id); return }
    do {
      if engine?.isRunning != true, engine.map(revive) != true {
        try assemble()
        if let listening { expectSound(listening) }
      }
      if whole, listening != nil, settles > .now() {
        DispatchQueue.main.asyncAfter(deadline: settles) { [weak self] in
          guard let self, self.currentBuffer == id else { return }
          self.play(id, pcm, whole: true)
        }
        return
      }
      schedule(frames)
    } catch {
      fail(Self.code(error))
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
    if window == nil { reassemble() } else { warm(at: .now() + 0.05) }
  }

  private func fail(_ fault: String) {
    let (heard, playing) = (window, currentBuffer)
    stop()
    if let heard { events.invokeMethod("lost", arguments: ["id": heard, "fault": fault]) }
    if let playing { events.invokeMethod("drained", arguments: ["id": playing]) }
  }

  @objc private func interrupted(_ notice: Notification) {
    let kind = (notice.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt)
      .flatMap(AVAudioSession.InterruptionType.init)
    guard kind == .began else { return }
    DispatchQueue.main.async { [weak self] in
      guard let self, self.engine != nil else { return }
      self.fail("interrupted")
    }
  }

  @objc private func audioReset() {
    DispatchQueue.main.async { [weak self] in
      guard let self, self.engine != nil else { return }
      self.fail("reset")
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

  @objc private func devicesChanged() {
    DispatchQueue.main.async { [weak self] in
      guard let self, let engine = self.engine, !engine.isRunning, !self.revive(engine) else { return }
      if let id = self.listening { self.recover(id, "changed") } else { self.reassemble() }
    }
  }

  private func restoreSession() {
    Self.inUse = false
    guard let settings = before else { return }
    before = nil
    let session = AVAudioSession.sharedInstance()
    try? session.setActive(false, options: .notifyOthersOnDeactivation)
    try? session.setCategory(settings.category, mode: settings.mode, options: settings.options)
  }

  @objc private func stop() {
    window = nil
    recovering = false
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

private final class WireVoice {
  private let format: AVAudioFormat?
  private var converter: AVAudioConverter?

  init(rate: Double) {
    format = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: rate, channels: 1, interleaved: true)
  }

  func bytes(_ samples: AVAudioPCMBuffer) -> Data? {
    guard let format, let voice = Self.firstChannel(samples) else { return nil }
    if converter?.inputFormat != voice.format { converter = AVAudioConverter(from: voice.format, to: format) }
    guard let converter else { return nil }
    let capacity = AVAudioFrameCount(
      Double(voice.frameLength) * format.sampleRate / voice.format.sampleRate) + 16
    guard let pcm = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: capacity) else { return nil }
    var given = false
    _ = converter.convert(to: pcm, error: nil) { _, status in
      if given { status.pointee = .noDataNow; return nil }
      given = true
      status.pointee = .haveData
      return voice
    }
    guard pcm.frameLength > 0, let raw = pcm.int16ChannelData?[0] else { return nil }
    return Data(bytes: raw, count: Int(pcm.frameLength) * 2)
  }

  private static func firstChannel(_ samples: AVAudioPCMBuffer) -> AVAudioPCMBuffer? {
    guard samples.format.channelCount > 1 || samples.format.commonFormat != .pcmFormatFloat32 else {
      return samples
    }
    guard samples.frameLength > 0, let from = samples.floatChannelData,
          let mono = AVAudioFormat(standardFormatWithSampleRate: samples.format.sampleRate, channels: 1),
          let voice = AVAudioPCMBuffer(pcmFormat: mono, frameCapacity: samples.frameLength),
          let to = voice.floatChannelData?[0] else { return nil }
    voice.frameLength = samples.frameLength
    let stride = samples.stride
    for frame in 0..<Int(samples.frameLength) { to[frame] = from[0][frame * stride] }
    return voice
  }
}

private final class Ear {
  private static let least = 0.02
  private static let queue = DispatchQueue(label: "wordperch.voice.ear", qos: .userInteractive)
  let node: AVAudioSinkNode
  let take: (UnsafePointer<AudioBufferList>, Int) -> Void
  private let arrived: DispatchSourceUserDataAdd

  init?(_ found: AVAudioFormat, _ wire: WireVoice, _ send: @escaping (Data) -> Void) {
    let ring = Ring(frames: Int(found.sampleRate))
    let least = Int(found.sampleRate * Self.least)
    guard found.commonFormat == .pcmFormatFloat32,
          let mono = AVAudioFormat(standardFormatWithSampleRate: found.sampleRate, channels: 1),
          let samples = AVAudioPCMBuffer(pcmFormat: mono, frameCapacity: AVAudioFrameCount(ring.room)),
          let to = samples.floatChannelData?[0] else { return nil }
    let arrived = DispatchSource.makeUserDataAddSource(queue: Self.queue)
    var waiting = 0
    arrived.setEventHandler { [unowned arrived] in
      waiting = min(ring.room, waiting + Int(arrived.data))
      guard waiting >= least else { return }
      ring.read(waiting, into: to)
      samples.frameLength = AVAudioFrameCount(waiting)
      waiting = 0
      wire.bytes(samples).map(send)
    }
    arrived.activate()
    self.arrived = arrived
    let take = { (list: UnsafePointer<AudioBufferList>, frames: Int) in
      ring.write(list, frames)
      arrived.add(data: UInt(frames))
    }
    self.take = take
    node = AVAudioSinkNode { _, frames, list in
      take(list, Int(frames))
      return noErr
    }
  }

  deinit { arrived.cancel() }
}

private final class Ring {
  let room: Int
  private let samples: UnsafeMutablePointer<Float>
  private var written = 0
  private var taken = 0

  init(frames: Int) {
    room = frames
    samples = .allocate(capacity: frames)
    samples.initialize(repeating: 0, count: frames)
  }

  deinit { samples.deallocate() }

  func write(_ list: UnsafePointer<AudioBufferList>, _ frames: Int) {
    let first = list.pointee.mBuffers
    guard let from = first.mData?.assumingMemoryBound(to: Float.self) else { return }
    let stride = max(1, Int(first.mNumberChannels))
    var at = written
    for frame in 0..<frames {
      samples[at] = from[frame * stride]
      at += 1
      if at == room { at = 0 }
    }
    written = at
  }

  func read(_ frames: Int, into to: UnsafeMutablePointer<Float>) {
    for frame in 0..<frames {
      to[frame] = samples[taken]
      taken += 1
      if taken == room { taken = 0 }
    }
  }
}
