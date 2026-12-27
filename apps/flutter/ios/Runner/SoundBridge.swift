import Flutter
import Foundation

final class SoundBridge {
  private let channel: FlutterMethodChannel
  private let fetch = SoundFetch.shared

  init(_ messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "wordperch/sounds", binaryMessenger: messenger)
    fetch.changed = { [weak self] in self?.channel.invokeMethod("changed", arguments: nil) }
    channel.setMethodCallHandler { [fetch] call, reply in
      func invalid() { reply(FlutterError(code: "invalid_sound", message: nil, details: nil)) }
      switch call.method {
      case "order":
        guard let given = call.arguments as? [String: Any], let owner = given["owner"] as? String,
              let files = given["files"] as? [[String: Any]] else { return invalid() }
        let orders = files.compactMap { Self.order($0, owner) }
        guard orders.count == files.count else { return invalid() }
        fetch.order(orders, cookie: given["cookie"] as? String) { reply(nil) }
      case "look":
        guard let owner = call.arguments as? String else { return invalid() }
        fetch.look(owner) { reply($0) }
      case "stop":
        fetch.stop(call.arguments as? String) { reply(nil) }
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
  }

  private static func order(_ file: [String: Any], _ owner: String) -> SoundOrder? {
    guard let recording = file["recording"] as? String, SoundShelf.allowed(recording),
          let part = file["part"] as? Int, part >= 0,
          let address = (file["address"] as? String).flatMap(URL.init(string:)),
          address.scheme == "https" || address.scheme == "http",
          let bytes = file["bytes"] as? NSNumber, bytes.int64Value > 0,
          let metered = file["metered"] as? Bool else { return nil }
    return SoundOrder(key: UUID().uuidString, owner: owner, recording: recording, part: part, address: address,
                      bytes: bytes.int64Value, tag: file["tag"] as? String, metered: metered)
  }
}
