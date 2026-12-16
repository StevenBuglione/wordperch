import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  private var speech: SpeechBridge?

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    speech = SpeechBridge(engineBridge.applicationRegistrar.messenger())
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    let channel = FlutterMethodChannel(
      name: "wordperch/installation",
      binaryMessenger: engineBridge.applicationRegistrar.messenger()
    )
    channel.setMethodCallHandler { call, result in
      let defaults = UserDefaults.standard
      let server = defaults.string(forKey: "wordperch.server")
      let cookies = defaults.string(forKey: "wordperch.session.cookies")
      func displayKey(_ key: String) -> Bool {
        key.range(of: "^(welcomed|mode|home[.]rows|fonts[.]kept[.][a-zA-Z0-9_-]{1,186}|saved[.](books|placesListed)|a11y[.](motion|solid|bold|detail|ring|follow)|notes[.]waiting|notes[.]lastReader|(cards|notes)[.]waiting[.]https?://.{1,1024}[.](reader|display)[.].{1,512}|reader[.]way|reader[.]wpm|reader[.]mode[.].{1,512}[.].{1,512}|listen[.](voice|rate)|reader[.](theme|textScale|font|spacing|letters|words|margins|justify|dropCaps|focusWpm|focusTop|focusWords|focusPause|focusFont)(@.{1,512})?|reader[.]translateTo|reader[.]pdfView[.].{1,512}|comic[.](direction|layout)@(book|series):.{1,512})$", options: .regularExpression) != nil
      }
      switch call.method {
      case "readDisplay":
        guard let keys = call.arguments as? [String], keys.allSatisfy(displayKey) else {
          result(FlutterError(code: "invalid_key", message: nil, details: nil))
          return
        }
        var values: [String: String] = [:]
        for key in keys { values[key] = defaults.string(forKey: "wordperch." + key) }
        result(values)
      case "writeDisplay":
        guard let changes = call.arguments as? [String: Any], changes.keys.allSatisfy(displayKey) else {
          result(FlutterError(code: "invalid_key", message: nil, details: nil))
          return
        }
        for (key, value) in changes { defaults.set(value as? String, forKey: "wordperch." + key) }
        result(nil)
      case "namespace":
        let key = "wordperch.keychain.namespace"
        let namespace = defaults.string(forKey: key) ?? UUID().uuidString
        defaults.set(namespace, forKey: key)
        result(namespace)
      case "installation":
        result(["server": server as Any, "cookies": cookies as Any, "tv": false,
                "transferred": defaults.bool(forKey: "wordperch.transferred")])
      case "finishImport":
        guard let snapshot = call.arguments as? [String: Any],
              server == (snapshot["server"] as? String),
              cookies == (snapshot["cookies"] as? String) else {
          result(false)
          return
        }
        defaults.set("[]", forKey: "wordperch.session.cookies")
        defaults.set(true, forKey: "wordperch.transferred")
        result(true)
      default:
        result(FlutterMethodNotImplemented)
      }
    }
  }
}
