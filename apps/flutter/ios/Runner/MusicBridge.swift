import AudioToolbox
import AVFoundation
import Flutter
import MediaPlayer
import UIKit
import UniformTypeIdentifiers

final class MusicBridge {
  private static var voices: [Int: MusicVoice] = [:]
  private static var shownBy: Int?
  static var sounding: Bool { voices.values.contains { $0.sounding } }
  static var showing: Bool { shownBy != nil }

  private let events: FlutterMethodChannel
  private let center = MPNowPlayingInfoCenter.default()
  private let remote = MPRemoteCommandCenter.shared()
  private var targets: [(command: MPRemoteCommand, target: Any)] = []
  private var artwork: MPMediaItemArtwork?

  init(_ messenger: FlutterBinaryMessenger) {
    events = FlutterMethodChannel(name: "wordperch/music", binaryMessenger: messenger)
    events.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(FlutterMethodNotImplemented); return }
      self.handle(call, reply)
    }
    let notices = NotificationCenter.default
    notices.addObserver(self, selector: #selector(interrupted(_:)),
        name: AVAudioSession.interruptionNotification, object: nil)
    notices.addObserver(self, selector: #selector(rerouted(_:)),
        name: AVAudioSession.routeChangeNotification, object: nil)
  }

  private func handle(_ call: FlutterMethodCall, _ reply: @escaping FlutterResult) {
    if call.method == "othersPlaying" {
      reply(AVAudioSession.sharedInstance().isOtherAudioPlaying && !Self.sounding)
      return
    }
    if call.method == "known" {
      reply(((call.arguments as? [String: Any])?["type"] as? String).flatMap(Self.known))
      return
    }
    guard let values = call.arguments as? [String: Any], let id = values["player"] as? Int else {
      reply(FlutterError(code: "invalid_music", message: nil, details: nil))
      return
    }
    let voice = Self.voices[id]
    switch call.method {
    case "load":
      guard let turn = values["turn"] as? Int,
            let length = values["length"] as? NSNumber,
            let type = values["type"] as? String else {
        reply(FlutterError(code: "invalid_music", message: nil, details: nil))
        return
      }
      let player = voice ?? MusicVoice(id, events)
      Self.voices[id] = player
      player.load(turn, length: length.int64Value, type: type, reply)
      return
    case "play":
      openSession()
      voice?.play()
    case "pause":
      voice?.pause()
    case "seek":
      if let seconds = values["seconds"] as? NSNumber { voice?.seek(seconds.doubleValue) }
    case "volume":
      if let level = values["level"] as? NSNumber { voice?.volume(level.floatValue) }
    case "rate":
      if let times = values["times"] as? NSNumber { voice?.rate(times.floatValue) }
    case "clear":
      voice?.clear()
    case "show":
      show(id, values)
    case "hide":
      hide(id)
    case "dispose":
      hide(id)
      Self.voices[id] = nil
      voice?.finish { [weak self] in self?.closeSession() }
    default:
      reply(FlutterMethodNotImplemented)
      return
    }
    reply(nil)
  }

  private static func known(_ type: String) -> Bool? {
    let codecs: [String: AudioFormatID] = [
      "audio/ogg; codecs=opus": kAudioFormatOpus, "audio/ogg; codecs=vorbis": 0x766F_7262,
    ]
    guard let codec = codecs[type] else { return nil }
    let property = kAudioFormatProperty_DecodeFormatIDs
    var size: UInt32 = 0
    guard AudioFormatGetPropertyInfo(property, 0, nil, &size) == noErr, size > 0 else { return nil }
    var decoded = [AudioFormatID](repeating: 0, count: Int(size) / MemoryLayout<AudioFormatID>.size)
    guard AudioFormatGetProperty(property, 0, nil, &size, &decoded) == noErr else { return nil }
    return decoded.contains(codec)
  }

  private func openSession() {
    guard !VoiceBridge.inUse else { return }
    let session = AVAudioSession.sharedInstance()
    if session.category != .playback {
      try? session.setCategory(.playback, mode: .default)
    }
    try? session.setActive(true)
  }

  private func closeSession() {
    guard !Self.sounding, !PlaybackBridge.showing, !VoiceBridge.inUse,
          AVAudioSession.sharedInstance().category == .playback else { return }
    try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
  }

  private func show(_ id: Int, _ item: [String: Any]) {
    guard !PlaybackBridge.showing,
          let title = item["title"] as? String,
          let playing = item["playing"] as? Bool,
          let seconds = item["seconds"] as? NSNumber else { return }
    if let cover = item["cover"] as? FlutterStandardTypedData {
      artwork = UIImage(data: cover.data).map { image in
        MPMediaItemArtwork(boundsSize: image.size) { _ in image }
      }
    }
    Self.shownBy = id
    var info: [String: Any] = [
      MPMediaItemPropertyTitle: title,
      MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.audio.rawValue,
      MPNowPlayingInfoPropertyElapsedPlaybackTime: seconds.doubleValue,
      MPNowPlayingInfoPropertyDefaultPlaybackRate: 1.0,
      MPNowPlayingInfoPropertyPlaybackRate: playing ? 1.0 : 0.0,
    ]
    info[MPMediaItemPropertyArtist] = item["artist"] as? String
    info[MPMediaItemPropertyPlaybackDuration] = (item["length"] as? NSNumber)?.doubleValue
    info[MPMediaItemPropertyArtwork] = artwork
    center.nowPlayingInfo = info
    listen(more: item["more"] as? Bool ?? false)
  }

  private func hide(_ id: Int) {
    guard Self.shownBy == id else { return }
    Self.shownBy = nil
    for entry in targets { entry.command.removeTarget(entry.target) }
    targets = []
    artwork = nil
    remote.nextTrackCommand.isEnabled = false
    if !PlaybackBridge.showing { center.nowPlayingInfo = nil }
  }

  private func listen(more: Bool) {
    remote.nextTrackCommand.isEnabled = more
    guard targets.isEmpty else { return }
    for (command, name) in [
      (remote.playCommand, "play"), (remote.pauseCommand, "pause"),
      (remote.togglePlayPauseCommand, "toggle"), (remote.nextTrackCommand, "next"),
    ] {
      if command !== remote.nextTrackCommand { command.isEnabled = true }
      let target = command.addTarget { [weak self] _ in
        guard let self else { return .commandFailed }
        self.tell(name)
        return .success
      }
      targets.append((command, target))
    }
  }

  private func tell(_ name: String) {
    DispatchQueue.main.async { [weak self] in
      self?.events.invokeMethod(name, arguments: [String: Any]())
    }
  }

  @objc private func interrupted(_ notice: Notification) {
    guard let kind = (notice.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt)
      .flatMap(AVAudioSession.InterruptionType.init) else { return }
    let options = (notice.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt)
      .map(AVAudioSession.InterruptionOptions.init(rawValue:)) ?? []
    if kind == .began {
      tell("interrupted")
    } else if options.contains(.shouldResume) {
      tell("resumed")
    }
  }

  @objc private func rerouted(_ notice: Notification) {
    let reason = (notice.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt)
      .flatMap(AVAudioSession.RouteChangeReason.init)
    if reason == .oldDeviceUnavailable { tell("unplugged") }
  }
}

private final class MusicVoice: NSObject, AVAssetResourceLoaderDelegate {
  private static let piece = 131_072
  private let id: Int
  private let events: FlutterMethodChannel
  private let player = AVPlayer()
  private let gap = PlaybackGap()
  private var turn = 0
  private var length: Int64 = 0
  private var type = ""
  private var requests: Set<AVAssetResourceLoadingRequest> = []
  private var loading: FlutterResult?
  private var ready = false
  private var wanted = false
  private var watchers: [NSKeyValueObservation] = []
  private var clock: Any?

  init(_ id: Int, _ events: FlutterMethodChannel) {
    self.id = id
    self.events = events
    super.init()
    player.actionAtItemEnd = .pause
    player.allowsExternalPlayback = false
    player.volume = 0
    clock = player.addPeriodicTimeObserver(
      forInterval: CMTime(value: 1, timescale: 2), queue: .main
    ) { [weak self] time in self?.place(time) }
    watchers.append(player.observe(\.timeControlStatus) { [weak self] _, _ in
      DispatchQueue.main.async { self?.pace() }
    })
    NotificationCenter.default.addObserver(self, selector: #selector(ended(_:)),
        name: .AVPlayerItemDidPlayToEndTime, object: nil)
    NotificationCenter.default.addObserver(self, selector: #selector(broke(_:)),
        name: .AVPlayerItemFailedToPlayToEndTime, object: nil)
  }

  var sounding: Bool { wanted && ready }

  func load(_ turn: Int, length: Int64, type: String, _ reply: @escaping FlutterResult) {
    clear()
    guard let address = URL(string: "wordperch-music://\(id)/\(turn)") else { reply(false); return }
    self.turn = turn
    self.length = length
    let plain = type.prefix { $0 != ";" }.trimmingCharacters(in: .whitespaces)
    self.type = UTType(mimeType: plain)?.identifier ?? AVFileType.mp3.rawValue
    loading = reply
    let asset = AVURLAsset(url: address)
    asset.resourceLoader.setDelegate(self, queue: .main)
    let item = AVPlayerItem(asset: asset)
    item.audioTimePitchAlgorithm = .timeDomain
    watchers = Array(watchers.prefix(1))
    watchers.append(item.observe(\.status) { [weak self] item, _ in
      DispatchQueue.main.async { self?.settle(item) }
    })
    player.replaceCurrentItem(with: item)
  }

  private func settle(_ item: AVPlayerItem) {
    guard item === player.currentItem else { return }
    switch item.status {
    case .readyToPlay:
      ready = true
      loading?(true)
      loading = nil
    case .failed:
      if let loading {
        self.loading = nil
        loading(false)
      } else {
        tell("failed")
      }
    default:
      return
    }
  }

  func play() {
    guard ready else { return }
    wanted = true
    player.play()
    gap.close()
  }

  func pause() {
    wanted = false
    player.pause()
  }

  func seek(_ seconds: Double) {
    player.seek(to: CMTime(seconds: seconds, preferredTimescale: 600),
                toleranceBefore: .zero, toleranceAfter: CMTime(value: 1, timescale: 2))
  }

  func volume(_ level: Float) { player.volume = level }

  func rate(_ times: Float) {
    player.defaultRate = times
    if wanted { player.rate = times }
  }

  func clear() {
    loading?(false)
    loading = nil
    ready = false
    turn = 0
    for request in requests { request.finishLoading(with: CancellationError()) }
    requests = []
    player.replaceCurrentItem(with: nil)
  }

  func finish(_ done: @escaping () -> Void) {
    let level = player.volume
    let steps = 10
    guard sounding, level > 0 else { close(); done(); return }
    var step = 0
    Timer.scheduledTimer(withTimeInterval: 0.025, repeats: true) { timer in
      step += 1
      self.player.volume = level * Float(steps - step) / Float(steps)
      guard step == steps else { return }
      timer.invalidate()
      self.close()
      done()
    }
  }

  private func close() {
    pause()
    clear()
    gap.close()
    if let clock { player.removeTimeObserver(clock) }
    clock = nil
    watchers = []
    NotificationCenter.default.removeObserver(self)
  }

  private func pace() {
    guard ready, wanted else { return }
    switch player.timeControlStatus {
    case .playing: tell("sounding")
    case .waitingToPlayAtSpecifiedRate: tell("waiting")
    default: return
    }
  }

  private func place(_ time: CMTime) {
    guard ready, wanted, time.isNumeric else { return }
    var values: [String: Any] = ["seconds": time.seconds]
    if let whole = player.currentItem?.duration, whole.isNumeric { values["length"] = whole.seconds }
    tell("place", values)
  }

  @objc private func ended(_ notice: Notification) {
    guard notice.object as? AVPlayerItem === player.currentItem, ready else { return }
    gap.open()
    tell("ended")
  }

  @objc private func broke(_ notice: Notification) {
    guard notice.object as? AVPlayerItem === player.currentItem, ready else { return }
    tell("failed")
  }

  private func tell(_ name: String, _ values: [String: Any] = [:]) {
    events.invokeMethod(name, arguments: values.merging(["player": id, "turn": turn]) { _, new in new })
  }

  func resourceLoader(_ loader: AVAssetResourceLoader,
                      shouldWaitForLoadingOfRequestedResource request: AVAssetResourceLoadingRequest) -> Bool {
    guard request.request.url?.lastPathComponent == String(turn) else { return false }
    if let about = request.contentInformationRequest {
      about.contentType = type
      about.contentLength = length
      about.isByteRangeAccessSupported = true
    }
    guard let wanted = request.dataRequest else {
      request.finishLoading()
      return true
    }
    requests.insert(request)
    let end = wanted.requestsAllDataToEndOfResource
      ? length : min(length, wanted.requestedOffset + Int64(wanted.requestedLength))
    give(request, wanted, from: wanted.requestedOffset, to: end)
    return true
  }

  func resourceLoader(_ loader: AVAssetResourceLoader, didCancel request: AVAssetResourceLoadingRequest) {
    requests.remove(request)
  }

  private func give(_ request: AVAssetResourceLoadingRequest,
                    _ wanted: AVAssetResourceLoadingDataRequest, from: Int64, to end: Int64) {
    guard requests.contains(request) else { return }
    guard from < end else {
      requests.remove(request)
      request.finishLoading()
      return
    }
    let count = min(Int64(Self.piece), end - from)
    events.invokeMethod("read", arguments: [
      "player": id, "turn": turn, "from": from, "count": count,
    ] as [String: Any]) { [weak self] answer in
      guard let self, self.requests.contains(request) else { return }
      guard let bytes = (answer as? FlutterStandardTypedData)?.data, !bytes.isEmpty else {
        self.requests.remove(request)
        request.finishLoading(with: URLError(.networkConnectionLost))
        return
      }
      wanted.respond(with: bytes)
      self.give(request, wanted, from: from + Int64(bytes.count), to: end)
    }
  }
}
