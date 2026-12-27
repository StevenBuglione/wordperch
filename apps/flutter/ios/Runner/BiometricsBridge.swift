import Flutter
import LocalAuthentication
import Security

final class BiometricsBridge {
  private(set) static var prompting = false
  private let channel: FlutterMethodChannel
  private let work = DispatchQueue(label: "com.wordperch.app.biometrics", qos: .userInitiated)

  init(_ messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "wordperch/biometrics", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(nil); return }
      let args = call.arguments as? [String: Any]
      if call.method == "available" {
        self.answer(reply) { Self.kind() }
        return
      }
      if call.method == "confirm" {
        guard let reason = args?["reason"] as? String else { reply(Self.invalid); return }
        self.confirm(reason, reply)
        return
      }
      guard let name = args?["name"] as? String else { reply(Self.invalid); return }
      switch call.method {
      case "keep":
        guard let secret = args?["secret"] as? String else { reply(Self.invalid); return }
        self.answer(reply) { Self.keep(name, Data(secret.utf8)) }
      case "release":
        guard let reason = args?["reason"] as? String else { reply(Self.invalid); return }
        self.release(name, reason, reply)
      case "forget":
        self.answer(reply) {
          Self.forget(name)
          return nil
        }
      case "kept":
        self.answer(reply) { Self.kept(name) }
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
  }

  private static let invalid = FlutterError(code: "invalid_request", message: nil, details: nil)

  private func answer(_ reply: @escaping FlutterResult, _ job: @escaping () -> Any?) {
    work.async {
      let value = job()
      DispatchQueue.main.async { reply(value) }
    }
  }

  private static func kind() -> String {
    let context = LAContext()
    var problem: NSError?
    let ready = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &problem)
    guard ready || problem?.code == LAError.biometryLockout.rawValue else { return "none" }
    switch context.biometryType {
    case .faceID: return "face"
    case .touchID: return "fingerprint"
    default: return "none"
    }
  }

  private func confirm(_ reason: String, _ reply: @escaping FlutterResult) {
    let context = LAContext()
    context.localizedFallbackTitle = ""
    Self.prompting = true
    context.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: reason) { passed, _ in
      DispatchQueue.main.async {
        Self.prompting = false
        reply(passed)
      }
    }
  }

  private static var service: String {
    let key = "wordperch.keychain.namespace"
    let defaults = UserDefaults.standard
    let namespace = defaults.string(forKey: key) ?? UUID().uuidString
    defaults.set(namespace, forKey: key)
    return "com.wordperch.app.biometrics." + namespace
  }

  private static func item(_ name: String) -> [String: Any] {
    [kSecClass as String: kSecClassGenericPassword,
     kSecAttrService as String: service,
     kSecAttrAccount as String: name,
     kSecAttrSynchronizable as String: false,
     kSecUseDataProtectionKeychain as String: true]
  }

  private static func keep(_ name: String, _ secret: Data) -> Bool {
    guard let access = SecAccessControlCreateWithFlags(
      nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, .biometryCurrentSet, nil) else { return false }
    forget(name)
    var entry = item(name)
    entry[kSecAttrAccessControl as String] = access
    entry[kSecValueData as String] = secret
    return SecItemAdd(entry as CFDictionary, nil) == errSecSuccess
  }

  private static func forget(_ name: String) {
    SecItemDelete(item(name) as CFDictionary)
  }

  private static func kept(_ name: String) -> Bool {
    let context = LAContext()
    context.interactionNotAllowed = true
    var query = item(name)
    query[kSecUseAuthenticationContext as String] = context
    query[kSecMatchLimit as String] = kSecMatchLimitOne
    let status = SecItemCopyMatching(query as CFDictionary, nil)
    return status == errSecSuccess || status == errSecInteractionNotAllowed
  }

  private func release(_ name: String, _ reason: String, _ reply: @escaping FlutterResult) {
    let context = LAContext()
    context.localizedReason = reason
    context.localizedFallbackTitle = ""
    var query = Self.item(name)
    query[kSecUseAuthenticationContext as String] = context
    query[kSecReturnData as String] = true
    query[kSecMatchLimit as String] = kSecMatchLimitOne
    Self.prompting = true
    work.async {
      var found: CFTypeRef?
      let status = SecItemCopyMatching(query as CFDictionary, &found)
      let secret = status == errSecSuccess
        ? (found as? Data).flatMap { String(data: $0, encoding: .utf8) } : nil
      DispatchQueue.main.async {
        Self.prompting = false
        reply(secret)
      }
    }
  }
}
