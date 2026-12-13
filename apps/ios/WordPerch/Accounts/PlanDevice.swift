#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW
import CryptoKit
import Foundation
import Security

struct PlanSlot: Equatable {
    let id: String
    init(server: String, reader: String, slot: Int32) throws {
        guard (0...2).contains(slot), planOpaque(reader, 128),
              reader.range(of: "[^a-zA-Z0-9_-]", options: .regularExpression) == nil,
              let url = URLComponents(string: server), let host = url.host, !host.isEmpty,
              url.scheme == "https" || (url.scheme == "http" && host == "127.0.0.1"),
              url.user == nil, url.password == nil, url.query == nil, url.fragment == nil else {
            throw PlanFailure.invalid
        }
        let origin = server.hasSuffix("/") ? String(server.dropLast()) : server
        id = Data(SHA256.hash(data: Data("v1\u{0}\(origin)\u{0}\(reader)\u{0}\(slot)".utf8))).url64
    }
}

struct PlanRecord: Codable {
    let client, subject: String?
    var session: PlanSession?
    var closing = false
    var hasPlanHistory = false
    var needsReview = false
    var preferred: PlanPreference?
    var modelRevision: String?
}

protocol PlanStorage {
    func host() throws -> String
    func read(_ slot: PlanSlot) throws -> PlanRecord?
    func save(_ record: PlanRecord, in slot: PlanSlot) throws
}

// The default access group is private to the signed app. No cloud synchronization or backup migration.
struct PlanKeychain: PlanStorage {
    private let service = "com.wordperch.app.personal.chatgpt.preview.v1"

    private func query(_ key: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
         kSecAttrAccount as String: key, kSecAttrSynchronizable as String: false,
         kSecUseDataProtectionKeychain as String: true]
    }

    private func get(_ key: String) throws -> Data? {
        var params = query(key)
        params[kSecReturnData as String] = true
        params[kSecMatchLimit as String] = kSecMatchLimitOne
        var item: CFTypeRef?
        let result = SecItemCopyMatching(params as CFDictionary, &item)
        if result == errSecItemNotFound { return nil }
        guard result == errSecSuccess, let value = item as? Data else { throw PlanFailure.storage }
        return value
    }

    private func put(_ key: String, _ data: Data) throws {
        let params = query(key)
        let fields = [kSecValueData as String: data as Any,
                      kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly as Any]
        let result = SecItemUpdate(params as CFDictionary, fields as CFDictionary)
        if result == errSecItemNotFound {
            let item = params.merging(fields) { _, new in new }
            guard SecItemAdd(item as CFDictionary, nil) == errSecSuccess else { throw PlanFailure.storage }
        } else if result != errSecSuccess { throw PlanFailure.storage }
    }

    func host() throws -> String {
        if let raw = try get("host") {
            guard let value = String(data: raw, encoding: .utf8), let id = UUID(uuidString: value)
            else { throw PlanFailure.storage }
            return "urn:uuid:" + id.uuidString.lowercased()
        }
        let value = UUID().uuidString.lowercased()
        try put("host", Data(value.utf8))
        return "urn:uuid:" + value
    }

    func read(_ slot: PlanSlot) throws -> PlanRecord? {
        guard let data = try get(slot.id) else { return nil }
        return try JSONDecoder().decode(PlanRecord.self, from: data)
    }

    func save(_ record: PlanRecord, in slot: PlanSlot) throws {
        try put(slot.id, JSONEncoder().encode(record))
    }
}

protocol PlanTransport {
    func send(_ endpoint: PlanEndpoint, body: String?) async throws -> Data
    func listModels(access: String) async throws -> Data
}

private final class NoForwarding: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
                    completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

struct PlanHTTP: PlanTransport {
    func send(_ endpoint: PlanEndpoint, body: String?) async throws -> Data {
        try requirePlan(endpoint != .models)
        try requirePlan((endpoint == .keys) == (body == nil) && (body?.utf8.count ?? 0) <= 65536)
        return try await request(endpoint, body: body)
    }

    func listModels(access: String) async throws -> Data {
        try requirePlan(planOpaque(access, 16384))
        return try await request(.models, body: nil, access: access)
    }

    private func request(_ endpoint: PlanEndpoint, body: String?, access: String? = nil) async throws -> Data {
        try requirePlan((endpoint == .models) == (access != nil))
        let config = URLSessionConfiguration.ephemeral
        config.httpShouldSetCookies = false
        config.httpCookieStorage = nil
        config.urlCache = nil
        config.urlCredentialStorage = nil
        config.timeoutIntervalForRequest = 15
        config.timeoutIntervalForResource = 30
        let client = URLSession(configuration: config, delegate: NoForwarding(), delegateQueue: nil)
        defer { client.invalidateAndCancel() }
        var request = URLRequest(url: endpoint.url, cachePolicy: .reloadIgnoringLocalCacheData)
        request.setValue("no-store", forHTTPHeaderField: "Cache-Control")
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        if let access { request.setValue("Bearer " + access, forHTTPHeaderField: "Authorization") }
        if let body {
            request.httpMethod = "POST"
            request.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
            request.httpBody = Data(body.utf8)
        }
        do {
            let (bytes, response) = try await client.bytes(for: request)
            guard let http = response as? HTTPURLResponse, http.url == endpoint.url else { throw PlanFailure.invalid }
            if endpoint == .models {
                switch http.statusCode {
                case 401: throw PlanListError.unauthorized
                case 403: throw PlanListError.permission
                case 402, 429: throw PlanListError.limit
                default: break
                }
            }
            if (500...599).contains(http.statusCode) { throw PlanFailure.unavailable }
            try requirePlan(http.statusCode == 200)
            let limit = endpoint == .models ? 1048576 : (endpoint == .keys ? 262144 : 65536)
            var result = Data()
            for try await byte in bytes {
                try requirePlan(result.count < limit)
                result.append(byte)
            }
            return result
        } catch is URLError {
            throw PlanFailure.unavailable
        }
    }
}
#endif
