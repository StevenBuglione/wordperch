import AVFoundation
import Flutter

final class AudioBridge: NSObject, AVAudioPlayerDelegate {
  private let events: FlutterMethodChannel
  private var player: AVAudioPlayer?
  private var ticks: Timer?
  private var turn = 0

  init(_ messenger: FlutterBinaryMessenger) {
    events = FlutterMethodChannel(name: "wordperch/audio", binaryMessenger: messenger)
    super.init()
    events.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(FlutterMethodNotImplemented); return }
      switch call.method {
      case "play":
        guard let input = call.arguments as? [String: Any],
              let id = input["turn"] as? Int,
              let audio = input["audio"] as? FlutterStandardTypedData else {
          reply(FlutterError(code: "invalid_audio", message: nil, details: nil))
          return
        }
        self.stop()
        self.turn = id
        if self.start(audio.data) {
          reply(nil)
        } else {
          self.stop()
          reply(FlutterError(code: "invalid_audio", message: nil, details: nil))
        }
      case "stop":
        self.stop()
        reply(nil)
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
  }

  private func start(_ audio: Data) -> Bool {
    let session = AVAudioSession.sharedInstance()
    try? session.setCategory(.playback, mode: .spokenAudio)
    try? session.setActive(true)
    guard let next = try? AVAudioPlayer(data: audio) else { return false }
    next.delegate = self
    player = next
    guard next.play() else { return false }
    PlaybackGap.shared.close()
    ticks = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { [weak self] _ in
      guard let self, let player = self.player, player.duration > 0 else { return }
      self.events.invokeMethod(
        "progress",
        arguments: [
          "turn": self.turn,
          "at": Int(player.currentTime * 1000),
          "fraction": player.currentTime / player.duration,
        ] as [String: Any])
    }
    return true
  }

  private func stop() {
    ticks?.invalidate()
    ticks = nil
    player?.delegate = nil
    player?.stop()
    player = nil
  }

  func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully ok: Bool) {
    finish(player, ok)
  }

  func audioPlayerDecodeErrorDidOccur(_ player: AVAudioPlayer, error: Error?) {
    finish(player, false)
  }

  private func finish(_ finished: AVAudioPlayer, _ ok: Bool) {
    guard finished === player else { return }
    let id = turn
    if ok { PlaybackGap.shared.open() }
    stop()
    events.invokeMethod("done", arguments: ["turn": id, "ok": ok] as [String: Any])
  }
}
