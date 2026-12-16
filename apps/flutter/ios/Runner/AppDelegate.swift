import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    let channel = FlutterMethodChannel(
      name: "wordperch/installation",
      binaryMessenger: engineBridge.applicationRegistrar.messenger()
    )
    channel.setMethodCallHandler { call, result in
      let defaults = UserDefaults.standard
      let server = defaults.string(forKey: "wordperch.server")
      let cookies = defaults.string(forKey: "wordperch.session.cookies")
      switch call.method {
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
