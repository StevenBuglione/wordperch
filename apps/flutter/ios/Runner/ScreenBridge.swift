import Flutter
import UIKit

final class ScreenBridge {
  private let channel: FlutterMethodChannel
  private var watching: NSObjectProtocol?

  init(_ messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "wordperch/screen", binaryMessenger: messenger)
    UIApplication.shared.isIdleTimerDisabled = false
    channel.setMethodCallHandler { call, reply in
      if call.method == "wantsSolid" {
        reply(UIAccessibility.isReduceTransparencyEnabled)
        return
      }
      if call.method == "zone" {
        reply(TimeZone.current.identifier)
        return
      }
      guard call.method == "stayOn", let on = call.arguments as? Bool else {
        reply(FlutterMethodNotImplemented)
        return
      }
      UIApplication.shared.isIdleTimerDisabled = on && UIApplication.shared.applicationState != .background
      reply(nil)
    }
    watching = NotificationCenter.default.addObserver(
      forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main
    ) { _ in
      UIApplication.shared.isIdleTimerDisabled = false
    }
  }

  deinit {
    if let watching { NotificationCenter.default.removeObserver(watching) }
  }
}
