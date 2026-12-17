#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW
import Foundation
import CryptoKit
import Security

// This adapter implements only the documented personal ChatGPT grant. It has no inference endpoint.
enum PlanFailure: Error { case invalid, interrupted, storage, unavailable }

func requirePlan(_ condition: Bool) throws {
    if !condition { throw PlanFailure.invalid }
}

extension Data {
    var url64: String {
        base64EncodedString().replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    init(url64 value: String) throws {
        let raw = value.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
        let padded = raw + String(repeating: "=", count: (4 - raw.count % 4) % 4)
        guard !value.isEmpty, let bytes = Data(base64Encoded: padded), bytes.url64 == value else {
            throw PlanFailure.invalid
        }
        self = bytes
    }
}

func planRandom() throws -> String {
    var bytes = [UInt8](repeating: 0, count: 32)
    guard SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes) == errSecSuccess else {
        throw PlanFailure.unavailable
    }
    return Data(bytes).url64
}

func planForm(_ fields: [(String, String)]) throws -> String {
    let safe = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
    return try fields.map { name, value in
        guard let string = value.addingPercentEncoding(withAllowedCharacters: safe) else { throw PlanFailure.invalid }
        return name + "=" + string
    }.joined(separator: "&")
}

func planOpaque(_ value: String, _ limit: Int) -> Bool {
    !value.isEmpty && value.utf8.count <= limit && value.utf8.allSatisfy { (33...126).contains($0) }
}

enum PlanEndpoint: String {
    case token = "/api/accounts/oauth/token"
    case keys = "/.well-known/jwks.json"
    case revoke = "/api/accounts/oauth/revoke"
    case models = "/models"
    static let issuer = "https://auth.openai.com"
    static let resource = "https://api.openai.com/v1"
    var url: URL { URL(string: (self == .models ? Self.resource : Self.issuer) + rawValue)! }
}

struct PlanCode {
    let client: String
    let form: String
}

struct PlanAuthorization {
    static let firstClient = "dynamic_agent_client"
    let state: String
    let nonce: String
    let verifier: String
    let host: String
    let savedClient: String?

    init(host: String, client: String?) throws {
        state = try planRandom()
        nonce = try planRandom()
        verifier = try planRandom()
        self.host = host
        savedClient = client
    }

    private func redirect(_ port: UInt16) -> String { "http://127.0.0.1:\(port)/auth/callback" }

    func start(port: UInt16) throws -> URL {
        try requirePlan(port > 0)
        var fields = [
            ("client_id", savedClient ?? Self.firstClient), ("ext_agent_host_id", host),
            ("response_type", "code"), ("redirect_uri", redirect(port)),
            ("scope", "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct"),
            ("resource", PlanEndpoint.resource), ("state", state), ("nonce", nonce),
            ("code_challenge", Data(SHA256.hash(data: Data(verifier.utf8))).url64),
            ("code_challenge_method", "S256")
        ]
        if savedClient == nil { fields.append(("agent_name_hint", "WordPerch")) }
        guard let url = URL(string: PlanEndpoint.issuer + "/api/accounts/authorize?" + (try planForm(fields)))
        else { throw PlanFailure.invalid }
        return url
    }

    func receive(header: Data, port: UInt16) throws -> PlanCode {
        try requirePlan(port > 0 && header.count <= 16384 && header.allSatisfy {
            (32...126).contains($0) || $0 == 13 || $0 == 10
        })
        let lines = String(decoding: header, as: UTF8.self).components(separatedBy: "\r\n")
        try requirePlan(lines.count >= 4 && lines.suffix(2).allSatisfy(\.isEmpty))
        let first = lines[0].components(separatedBy: " ")
        try requirePlan(first.count == 3 && first[0] == "GET" && first[2] == "HTTP/1.1")
        var seenHost = false
        for line in lines.dropFirst().dropLast(2) {
            let parts = line.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
            try requirePlan(parts.count == 2 && !parts[0].isEmpty &&
                parts[0].utf8.allSatisfy { (48...57).contains($0) || (65...90).contains($0) ||
                    (97...122).contains($0) || $0 == 45 })
            try requirePlan(!line.contains("\r") && !line.contains("\n"))
            switch parts[0].lowercased() {
            case "host":
                try requirePlan(!seenHost && parts[1].trimmingCharacters(in: .whitespaces) == "127.0.0.1:\(port)")
                seenHost = true
            case "transfer-encoding", "content-length", "forwarded", "x-forwarded-host": throw PlanFailure.invalid
            default: break
            }
        }
        let target = first[1]
        try requirePlan(seenHost && target.hasPrefix("/auth/callback?") && !target.contains("#") && target.count <= 8207)
        var fields = [String: String]()
        for pair in target.dropFirst("/auth/callback?".count).split(separator: "&", omittingEmptySubsequences: false) {
            let items = pair.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false)
            guard items.count == 2, let key = items[0].removingPercentEncoding, !key.isEmpty,
                  let value = items[1].replacingOccurrences(of: "+", with: " ").removingPercentEncoding,
                  fields.updateValue(value, forKey: key) == nil else { throw PlanFailure.invalid }
        }
        try requirePlan(fields["state"] == state && (fields["iss"] ?? PlanEndpoint.issuer) == PlanEndpoint.issuer)
        if fields["error"] != nil { throw PlanFailure.interrupted }
        guard let client = fields["client_id"] ?? savedClient,
              client != Self.firstClient, savedClient == nil || savedClient == client,
              planOpaque(client, 256), client.range(of: "[^a-zA-Z0-9_.-]", options: .regularExpression) == nil,
              let code = fields["code"], planOpaque(code, 4096) else { throw PlanFailure.invalid }
        return PlanCode(client: client, form: try planForm([
            ("grant_type", "authorization_code"), ("client_id", client), ("code", code),
            ("code_verifier", verifier), ("redirect_uri", redirect(port)), ("resource", PlanEndpoint.resource)
        ]))
    }
}
#endif
