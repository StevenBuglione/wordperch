import AVFoundation
import Flutter

final class SpeechBridge: NSObject, AVSpeechSynthesizerDelegate {
  private let synth = AVSpeechSynthesizer()
  private var active: AVSpeechUtterance?
  private var turn = 0
  private let events: FlutterMethodChannel

  init(_ messenger: FlutterBinaryMessenger) {
    events = FlutterMethodChannel(name: "wordperch/speech", binaryMessenger: messenger)
    super.init()
    synth.delegate = self
    events.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(FlutterMethodNotImplemented); return }
      switch call.method {
      case "voices":
        reply(self.voices.map { v in
          ["id": v.identifier, "name": v.name,
           "language": Locale.current.localizedString(forIdentifier: v.language) ?? v.language]
        })
      case "speak":
        guard let input = call.arguments as? [String: Any],
              let text = input["text"] as? String,
              let id = input["turn"] as? Int,
              let rate = input["rate"] as? NSNumber else {
          reply(FlutterError(code: "invalid_speech", message: nil, details: nil))
          return
        }
        self.stop()
        let local = input["local"] as? Bool == true
        let choice = input["voice"] as? String
        let selected = choice.flatMap { AVSpeechSynthesisVoice(identifier: $0) }
          ?? (local && choice != nil ? nil : AVSpeechSynthesisVoice(language: Locale.current.languageCode))
        if local && !self.voices.contains(where: { $0.identifier == selected?.identifier }) {
          reply(FlutterError(code: "missing_voice", message: nil, details: nil))
          return
        }
        let audio = AVAudioSession.sharedInstance()
        try? audio.setCategory(.playback, mode: .spokenAudio)
        try? audio.setActive(true)
        let phrase = AVSpeechUtterance(string: text)
        phrase.voice = selected
        phrase.rate = min(AVSpeechUtteranceMaximumSpeechRate, AVSpeechUtteranceDefaultSpeechRate * rate.floatValue)
        self.active = phrase
        self.turn = id
        self.synth.speak(phrase)
        PlaybackGap.shared.close()
        reply(nil)
      case "stop":
        self.stop()
        reply(nil)
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
  }

  private var voices: [AVSpeechSynthesisVoice] {
    let language = Locale.current.languageCode ?? "en"
    return AVSpeechSynthesisVoice.speechVoices().filter { $0.language.hasPrefix(language) }
      .sorted { a, b in a.quality == b.quality ? a.name < b.name : a.quality.rawValue > b.quality.rawValue }
  }

  private func stop() {
    active = nil
    if synth.isSpeaking { synth.stopSpeaking(at: .immediate) }
  }

  func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer,
                         willSpeakRangeOfSpeechString range: NSRange, utterance: AVSpeechUtterance) {
    guard active === utterance else { return }
    events.invokeMethod("word", arguments: ["turn": turn, "start": range.location, "end": NSMaxRange(range)])
  }

  func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
    finish(utterance, true)
  }

  func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
    finish(utterance, false)
  }

  private func finish(_ utterance: AVSpeechUtterance, _ ok: Bool) {
    guard active === utterance else { return }
    active = nil
    if ok { PlaybackGap.shared.open() }
    events.invokeMethod("done", arguments: ["turn": turn, "ok": ok] as [String: Any])
  }
}
