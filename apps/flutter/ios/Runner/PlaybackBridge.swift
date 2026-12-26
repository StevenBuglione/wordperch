import AVFoundation
import Flutter
import MediaPlayer
import UIKit

final class PlaybackGap {
  static let shared = PlaybackGap()
  private var task = UIBackgroundTaskIdentifier.invalid

  func open() {
    close()
    task = UIApplication.shared.beginBackgroundTask(withName: "Listen") { [weak self] in self?.close() }
  }

  func close() {
    guard task != .invalid else { return }
    UIApplication.shared.endBackgroundTask(task)
    task = .invalid
  }
}

final class PlaybackBridge {
  private(set) static var showing = false
  private let events: FlutterMethodChannel
  private let center = MPNowPlayingInfoCenter.default()
  private let remote = MPRemoteCommandCenter.shared()
  private var targets: [(command: MPRemoteCommand, target: Any)] = []
  private var tracks: [(command: MPRemoteCommand, target: Any)] = []
  private var artwork: MPMediaItemArtwork?
  private var length = 0.0

  init(_ messenger: FlutterBinaryMessenger) {
    events = FlutterMethodChannel(name: "wordperch/playback", binaryMessenger: messenger)
    events.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(FlutterMethodNotImplemented); return }
      switch call.method {
      case "show":
        guard let item = call.arguments as? [String: Any], self.show(item) else {
          reply(FlutterError(code: "invalid_playback", message: nil, details: nil))
          return
        }
        reply(nil)
      case "clear":
        self.clear()
        reply(nil)
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
    let notices = NotificationCenter.default
    notices.addObserver(self, selector: #selector(interrupted(_:)),
        name: AVAudioSession.interruptionNotification, object: nil)
    notices.addObserver(self, selector: #selector(rerouted(_:)),
        name: AVAudioSession.routeChangeNotification, object: nil)
  }

  private func show(_ item: [String: Any]) -> Bool {
    guard let title = item["title"] as? String,
          let playing = item["playing"] as? Bool,
          let rate = item["rate"] as? NSNumber else { return false }
    if let cover = item["artwork"] as? FlutterStandardTypedData {
      artwork = UIImage(data: cover.data).map { image in
        MPMediaItemArtwork(boundsSize: image.size) { _ in image }
      }
    }
    let film = item["film"] as? Bool == true
    let kind: MPNowPlayingInfoMediaType = film ? .video : .audio
    let duration = (item["duration"] as? NSNumber)?.doubleValue
    length = duration ?? 0
    var info: [String: Any] = [
      MPMediaItemPropertyTitle: title,
      MPNowPlayingInfoPropertyMediaType: kind.rawValue,
      MPNowPlayingInfoPropertyDefaultPlaybackRate: 1.0,
      MPNowPlayingInfoPropertyPlaybackRate: playing ? rate.doubleValue : 0.0,
    ]
    info[MPMediaItemPropertyPlaybackDuration] = duration
    info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = (item["elapsed"] as? NSNumber)?.doubleValue
    info[MPMediaItemPropertyArtist] = item["author"] as? String
    info[MPMediaItemPropertyAlbumTitle] = item["book"] as? String
    info[MPMediaItemPropertyArtwork] = artwork
    Self.showing = true
    center.nowPlayingInfo = info
    listen()
    trackButtons(skip: film)
    remote.skipBackwardCommand.preferredIntervals = [item["back"] as? NSNumber ?? 15]
    remote.skipForwardCommand.preferredIntervals = [item["ahead"] as? NSNumber ?? 15]
    remote.changePlaybackPositionCommand.isEnabled = duration != nil
    return true
  }

  private func clear() {
    for entry in targets { entry.command.removeTarget(entry.target) }
    targets = []
    trackButtons(skip: false)
    artwork = nil
    Self.showing = false
    if !MusicBridge.showing { center.nowPlayingInfo = nil }
    PlaybackGap.shared.close()
    guard !MusicBridge.sounding, !VoiceBridge.inUse else { return }
    try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
  }

  private func listen() {
    guard targets.isEmpty else { return }
    targets = [
      on(remote.playCommand) { _ in ("play", nil) },
      on(remote.pauseCommand) { _ in ("pause", nil) },
      on(remote.togglePlayPauseCommand) { _ in ("toggle", nil) },
      on(remote.skipForwardCommand) { event in
        ("skip", (event as? MPSkipIntervalCommandEvent)?.interval ?? 15)
      },
      on(remote.skipBackwardCommand) { event in
        ("skip", -((event as? MPSkipIntervalCommandEvent)?.interval ?? 15))
      },
      on(remote.changePlaybackPositionCommand) { [weak self] event in
        guard let self, self.length > 0,
              let place = (event as? MPChangePlaybackPositionCommandEvent)?.positionTime else { return nil }
        return ("seek", min(max(place / self.length, 0), 1))
      },
    ]
  }

  private func trackButtons(skip: Bool) {
    guard skip == tracks.isEmpty else { return }
    if skip {
      tracks = [
        on(remote.nextTrackCommand) { _ in ("skip", 10) },
        on(remote.previousTrackCommand) { _ in ("skip", -10) },
      ]
      return
    }
    for entry in tracks {
      entry.command.removeTarget(entry.target)
      entry.command.isEnabled = false
    }
    tracks = []
  }

  private func on(_ command: MPRemoteCommand,
                  _ action: @escaping (MPRemoteCommandEvent) -> (String, Double?)?)
      -> (command: MPRemoteCommand, target: Any) {
    command.isEnabled = true
    let target = command.addTarget { [weak self] event in
      guard let self, let (name, value) = action(event) else { return .commandFailed }
      self.events.invokeMethod(name, arguments: value)
      return .success
    }
    return (command, target)
  }

  @objc private func interrupted(_ notice: Notification) {
    guard let kind = (notice.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt)
      .flatMap(AVAudioSession.InterruptionType.init) else { return }
    let options = (notice.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt)
      .map(AVAudioSession.InterruptionOptions.init(rawValue:)) ?? []
    let name = kind == .began ? "interrupted" : options.contains(.shouldResume) ? "resume" : nil
    guard let name else { return }
    DispatchQueue.main.async { [weak self] in self?.events.invokeMethod(name, arguments: nil) }
  }

  @objc private func rerouted(_ notice: Notification) {
    let reason = (notice.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt)
      .flatMap(AVAudioSession.RouteChangeReason.init)
    guard reason == .oldDeviceUnavailable else { return }
    DispatchQueue.main.async { [weak self] in self?.events.invokeMethod("pause", arguments: nil) }
  }
}
