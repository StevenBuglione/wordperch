import CommonCrypto
import Flutter
import UIKit

final class LockBridge {
  private(set) static var guarding = false
  private static let personal = "^wordperch[.](adding|alerts|push|search|chat|notebook|ask|home|films|fonts|saved|notes|cards|places|reader|listen|speech|comic)[.]"
  private static let unsent = "^wordperch[.]((notes|cards)[.]waiting([.].+)?|notes[.](drafts|words)[.].+|places[.]left[.].+|notebook[.]unsent[.].+|chat[.]drafts[.].+|saved[.](books|recordings))$"
  private let channel: FlutterMethodChannel
  private let work = DispatchQueue(label: "com.wordperch.app.lock", qos: .userInitiated)
  private var canvas = UIColor.black
  private var cover: UIWindow?
  private var watching: [NSObjectProtocol] = []

  init(_ messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "wordperch/lock", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(nil); return }
      let args = call.arguments as? [String: Any]
      switch call.method {
      case "uptime":
        reply(Int(clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) / 1_000_000))
      case "derive":
        guard let password = args?["password"] as? String,
              let salt = (args?["salt"] as? FlutterStandardTypedData)?.data,
              let rounds = args?["rounds"] as? Int, rounds > 0, rounds <= Int(UInt32.max) else {
          reply(FlutterError(code: "invalid_request", message: nil, details: nil))
          return
        }
        self.derive(password, [UInt8](salt), UInt32(rounds), reply)
      case "guard":
        self.canvas = Self.color(args?["canvas"] as? Int ?? 0)
        Self.guarding = args?["on"] as? Bool == true
        if Self.guarding { LibraryShelf.hide() } else { self.uncover() }
        reply(nil)
      case "reveal":
        if UIApplication.shared.applicationState == .active { self.uncover() }
        reply(nil)
      case "closed":
        Self.dismissShared()
        reply(nil)
      case "leave":
        reply(nil)
      case "unsent":
        reply(Self.stored(Self.unsent).compactMapValues { $0 as? String })
      case "erase":
        for key in Self.stored(Self.personal).keys {
          UserDefaults.standard.removeObject(forKey: "wordperch." + key)
        }
        reply(nil)
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
    let center = NotificationCenter.default
    watching = [
      center.addObserver(forName: UIApplication.willResignActiveNotification, object: nil, queue: .main) { [weak self] _ in
        if !BiometricsBridge.prompting { self?.hide() }
      },
      center.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { [weak self] _ in
        self?.hide()
      },
      center.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
        if self?.cover != nil { self?.channel.invokeMethod("front", arguments: nil) }
      },
    ]
  }

  deinit {
    watching.forEach(NotificationCenter.default.removeObserver)
  }

  private func derive(_ password: String, _ salt: [UInt8], _ rounds: UInt32, _ reply: @escaping FlutterResult) {
    work.async {
      let size = 32
      var key = [UInt8](repeating: 0, count: size)
      let status = CCKeyDerivationPBKDF(
        CCPBKDFAlgorithm(kCCPBKDF2), password, password.utf8.count, salt, salt.count,
        CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), rounds, &key, size)
      let result: Any = status == Int32(kCCSuccess)
        ? FlutterStandardTypedData(bytes: Data(key))
        : FlutterError(code: "unavailable", message: nil, details: nil)
      DispatchQueue.main.async { reply(result) }
    }
  }

  private static func color(_ value: Int) -> UIColor {
    UIColor(red: CGFloat((value >> 16) & 0xff) / 255, green: CGFloat((value >> 8) & 0xff) / 255,
            blue: CGFloat(value & 0xff) / 255, alpha: 1)
  }

  private static func stored(_ pattern: String) -> [String: Any] {
    var found: [String: Any] = [:]
    for (key, value) in UserDefaults.standard.dictionaryRepresentation()
    where key.range(of: pattern, options: .regularExpression) != nil {
      found[String(key.dropFirst("wordperch.".count))] = value
    }
    return found
  }

  private static var scenes: [UIWindowScene] {
    UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
      .filter { $0.session.role == .windowApplication }
  }

  private static func dismissShared() {
    for window in scenes.flatMap(\.windows) {
      var top = window.rootViewController
      while let next = top?.presentedViewController {
        if next is UIActivityViewController {
          top?.dismiss(animated: false)
          break
        }
        top = next
      }
    }
  }

  private func hide() {
    guard Self.guarding, cover == nil, let scene = Self.scenes.first else { return }
    let window = UIWindow(windowScene: scene)
    let page = UIViewController()
    page.view.backgroundColor = canvas
    page.view.accessibilityElementsHidden = true
    window.rootViewController = page
    window.windowLevel = .alert + 1
    window.isHidden = false
    cover = window
  }

  private func uncover() {
    cover?.isHidden = true
    cover = nil
  }
}
