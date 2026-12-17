#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW
import Flutter
import Foundation

/// Only the account menu crosses the bridge. SystemSignIn and PlanRuntime
/// retain the browser session, credentials, model identifiers and choice keys.
@MainActor
enum AccountPreview {
  private static let runtime = PlanRuntime(storage: PlanKeychain(), browser: SystemSignIn(),
                                           transport: PlanHTTP())
  private struct Command: Decodable {
    let provider, reader, action: String
    let slot: Int32?
    let choice: String?
  }
  private struct Reply: Encodable {
    let state, notice: String
    let preferredModel: String?
    let models: PlanMenu?
  }

  static func register(_ messenger: FlutterBinaryMessenger) {
    let channel = FlutterMethodChannel(name: "wordperch/account-preview", binaryMessenger: messenger)
    channel.setMethodCallHandler { call, finish in
      guard call.method == "account" else { finish(FlutterMethodNotImplemented); return }
      guard let args = call.arguments as? [String: String],
            let server = args["server"], let raw = args["command"], raw.utf8.count <= 512,
            let command = try? JSONDecoder().decode(Command.self, from: Data(raw.utf8)),
            command.provider == "CHATGPT",
            ["STATUS", "CONNECT", "CANCEL", "ACKNOWLEDGE", "REVOKE", "LIST_MODELS",
             "PREFER_MODEL", "CLEAR_MODEL"].contains(command.action),
            let slot = try? PlanSlot(server: server, reader: command.reader, slot: command.slot ?? 0)
      else { finish(nil); return }
      Task { @MainActor in
        let result = await runtime.perform(slot: slot, action: command.action, choice: command.choice)
        guard result.state != "KEY", result.models == nil || command.action == "LIST_MODELS",
              let data = try? JSONEncoder().encode(Reply(
                state: result.state, notice: result.notice,
                preferredModel: result.preferred, models: result.models
              )), data.count <= 65536 else { finish(nil); return }
        finish(String(data: data, encoding: .utf8))
      }
    }
  }
}
#endif
