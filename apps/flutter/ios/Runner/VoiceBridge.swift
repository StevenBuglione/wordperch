import AVFoundation
import Flutter
import UIKit

/// Talk uses a separate, short-lived audio graph. No audio is persisted.
/// Playback alone never touches the input node or requests record permission.
final class VoiceBridge {
  private let events: FlutterMethodChannel
  private var input: AVAudioEngine?
  private var output: AVAudioEngine?
  private var player: AVAudioPlayerNode?
  private var window: Int?
  private var currentBuffer: Int?
  private var activeSession = false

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
      case "silence": self.silence()
      case "release": self.stop()
      default: reply(FlutterMethodNotImplemented); return
      }
      reply(nil)
    }
    NotificationCenter.default.addObserver(self, selector: #selector(stop),
        name: UIApplication.didEnterBackgroundNotification, object: nil)
  }

  private func hear(_ id: Int, _ reply: @escaping FlutterResult) {
    stopHearing()
    window = id
    let permission: (Bool) -> Void = { [weak self] granted in
      DispatchQueue.main.async {
        guard let self, granted, self.window == id else { reply(false); return }
        do { reply(try self.capture(id)) }
        catch { self.stopHearing(); reply(false) }
      }
    }
    if #available(iOS 17.0, *) {
      AVAudioApplication.requestRecordPermission(completionHandler: permission)
    } else {
      AVAudioSession.sharedInstance().requestRecordPermission(permission)
    }
  }

  private func capture(_ id: Int) throws -> Bool {
    let session = AVAudioSession.sharedInstance()
    try session.setCategory(.playAndRecord, mode: .voiceChat, options: [.defaultToSpeaker, .allowBluetooth])
    try session.setActive(true)
    activeSession = true
    let engine = AVAudioEngine()
    let mic = engine.inputNode
    let from = mic.outputFormat(forBus: 0)
    guard from.sampleRate > 0, from.channelCount > 0,
          let wire = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 24000, channels: 1, interleaved: true),
          let converter = AVAudioConverter(from: from, to: wire) else {
      stopHearing()
      return false
    }
    input = engine
    mic.installTap(onBus: 0, bufferSize: AVAudioFrameCount(from.sampleRate / 10), format: from) { [weak self] samples, _ in
      let capacity = AVAudioFrameCount(Double(samples.frameLength) * 24000 / from.sampleRate) + 16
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
    try engine.start()
    return true
  }

  private func stopHearing() {
    window = nil
    input?.inputNode.removeTap(onBus: 0)
    input?.stop()
    input = nil
    deactivateIfIdle()
  }

  private func play(_ id: Int, _ pcm: Data) {
    currentBuffer = id
    let count = AVAudioFrameCount(pcm.count / 2)
    guard count > 0,
          let format = AVAudioFormat(standardFormatWithSampleRate: 24000, channels: 1),
          let frames = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: count),
          let floats = frames.floatChannelData?[0] else { drained(id); return }
    do {
      if output == nil {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playback, mode: .spokenAudio)
        try session.setActive(true)
        activeSession = true
        let engine = AVAudioEngine()
        let speaker = AVAudioPlayerNode()
        engine.attach(speaker)
        engine.connect(speaker, to: engine.mainMixerNode, format: format)
        try engine.start()
        output = engine
        player = speaker
      }
      frames.frameLength = count
      for i in 0..<Int(count) {
        let sample = UInt16(pcm[i * 2]) | (UInt16(pcm[i * 2 + 1]) << 8)
        floats[i] = Float(Int16(bitPattern: sample)) / 32768
      }
      guard let player, output?.isRunning == true else { drained(id); return }
      player.scheduleBuffer(frames, completionCallbackType: .dataPlayedBack) { [weak self] _ in
        DispatchQueue.main.async { self?.drained(id) }
      }
      if !player.isPlaying { player.play() }
    } catch { drained(id) }
  }

  private func drained(_ id: Int) {
    guard id == currentBuffer else { return }
    silence()
    events.invokeMethod("drained", arguments: ["id": id])
  }

  private func silence() {
    currentBuffer = nil
    player?.stop()
    player = nil
    output?.stop()
    output = nil
    deactivateIfIdle()
  }

  private func deactivateIfIdle() {
    if activeSession, output == nil, input == nil {
      try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
      activeSession = false
    }
  }

  @objc private func stop() {
    stopHearing()
    silence()
  }

  deinit {
    NotificationCenter.default.removeObserver(self)
    stop()
  }
}
