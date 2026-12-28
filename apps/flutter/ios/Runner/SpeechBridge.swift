import AVFoundation
import Flutter

final class SpeechBridge: NSObject, AVSpeechSynthesizerDelegate {
  private let looking = DispatchQueue(label: "wordperch.voices", qos: .userInitiated)
  private let synth = AVSpeechSynthesizer()
  private var active: AVSpeechUtterance?
  private var turn = 0
  private var asked = 0
  private let events: FlutterMethodChannel

  init(_ messenger: FlutterBinaryMessenger) {
    events = FlutterMethodChannel(name: "wordperch/speech", binaryMessenger: messenger)
    super.init()
    synth.delegate = self
    events.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(FlutterMethodNotImplemented); return }
      switch call.method {
      case "voices":
        self.looking.async {
          let found = Self.voices.map { v in
            ["id": v.identifier, "name": v.name,
             "language": Locale.current.localizedString(forIdentifier: v.language) ?? v.language]
          }
          DispatchQueue.main.async { reply(found) }
        }
      case "speak":
        guard let input = call.arguments as? [String: Any],
              let text = input["text"] as? String,
              let id = input["turn"] as? Int,
              let rate = input["rate"] as? NSNumber else {
          reply(FlutterError(code: "invalid_speech", message: nil, details: nil))
          return
        }
        self.stop()
        self.turn = id
        let mine = self.asked
        let local = input["local"] as? Bool == true
        let choice = input["voice"] as? String
        self.looking.async {
          let selected = Self.voice(choice, local)
          let missing = local && !Self.voices.contains { $0.identifier == selected?.identifier }
          DispatchQueue.main.async {
            guard self.asked == mine else { reply(nil); return }
            if missing {
              reply(FlutterError(code: "missing_voice", message: nil, details: nil))
              return
            }
            self.say(text, selected, rate.floatValue)
            reply(nil)
          }
        }
      case "stop":
        self.stop()
        reply(nil)
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
  }

  private func say(_ text: String, _ voice: AVSpeechSynthesisVoice?, _ rate: Float) {
    let audio = AVAudioSession.sharedInstance()
    try? audio.setCategory(.playback, mode: .spokenAudio)
    try? audio.setActive(true)
    let phrase = AVSpeechUtterance(string: text)
    phrase.voice = voice
    phrase.rate = min(AVSpeechUtteranceMaximumSpeechRate, AVSpeechUtteranceDefaultSpeechRate * rate)
    active = phrase
    synth.speak(phrase)
    PlaybackGap.shared.close()
  }

  private static func voice(_ choice: String?, _ local: Bool) -> AVSpeechSynthesisVoice? {
    let found = choice.flatMap { AVSpeechSynthesisVoice(identifier: $0) }
    let retired = found.map(isNovelty) ?? false
    if retired || choice == nil { return usual }
    return found ?? (local ? nil : usual)
  }

  private static var voices: [AVSpeechSynthesisVoice] {
    let language = Locale.current.languageCode ?? "en"
    return AVSpeechSynthesisVoice.speechVoices()
      .filter { $0.language.hasPrefix(language) && !isNovelty($0) }
      .sorted { a, b in
        if a.quality != b.quality { return a.quality.rawValue > b.quality.rawValue }
        if isSynthetic(a) != isSynthetic(b) { return isSynthetic(b) }
        return a.name < b.name
      }
  }

  private static var usual: AVSpeechSynthesisVoice? {
    let system = AVSpeechSynthesisVoice(language: Locale.current.languageCode)
    let region = system?.language ?? Locale.current.identifier(.bcp47)
    let better = voices.filter { $0.quality != .default }
    return better.first { $0.language == region } ?? better.first ?? system ?? voices.first
  }

  private static func isNovelty(_ voice: AVSpeechSynthesisVoice) -> Bool {
    voice.voiceTraits.contains(.isNoveltyVoice)
  }

  private static func isSynthetic(_ voice: AVSpeechSynthesisVoice) -> Bool {
    voice.identifier.hasPrefix("com.apple.eloquence.")
  }

  private func stop() {
    asked += 1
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
