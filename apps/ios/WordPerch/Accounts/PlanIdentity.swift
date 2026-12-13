#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW
import Foundation
import Security

struct PlanTokens: Decodable {
    let token_type: String
    let expires_in: Int64
    let access_token: String
    let refresh_token: String?
    let id_token: String
    let scope: String?

    func session(now: Int64) throws -> PlanSession {
        try requirePlan(token_type.lowercased() == "bearer" && (1...31_536_000).contains(expires_in))
        try requirePlan(planOpaque(access_token, 16384) && refresh_token.map { planOpaque($0, 8192) } != false)
        let scopes = (scope ?? "").split(separator: " ").map(String.init)
        return PlanSession(expires: now + expires_in, access: access_token, refresh: refresh_token, scopes: scopes)
    }
}

struct PlanSession: Codable {
    let expires: Int64
    let access: String
    let refresh: String?
    let scopes: [String]
    var plan: Bool { scopes.contains("resource.invoke") && scopes.contains("chatgpt.tokens.use.direct") }
}

// Keys come only from the provider JWKS. Never follow header URLs or accept an embedded key.
enum PlanIdentity {
    private struct Header: Decodable { let alg, kid: String }
    private struct JWKS: Decodable { let keys: [JWK] }
    private struct JWK: Decodable {
        let kid: String?
        let kty: String
        let use, alg, n, e: String?
        let key_ops: [String]?
    }
    private struct Claims: Decodable {
        let sub, iss, nonce: String
        let exp, iat: Int64
        let nbf: Int64?
        let azp: String?
    }

    // Encode the public RSA modulus and exponent as PKCS #1 for Security.framework.
    private static func der(_ tag: UInt8, _ value: Data) -> Data {
        let length = value.count
        if length < 128 { return Data([tag, UInt8(length)]) + value }
        if length < 256 { return Data([tag, 0x81, UInt8(length)]) + value }
        return Data([tag, 0x82, UInt8(length >> 8), UInt8(length & 0xff)]) + value
    }

    static func subject(token: String, client: String, nonce: String, keys: Data, now: Int64) throws -> String {
        try requirePlan(planOpaque(token, 16384))
        let parts = token.components(separatedBy: ".")
        try requirePlan(parts.count == 3)
        let header = try Data(url64: parts[0])
        let decoder = JSONDecoder()
        let meta = try decoder.decode(Header.self, from: header)
        guard meta.alg == "RS256", planOpaque(meta.kid, 256),
              let properties = try JSONSerialization.jsonObject(with: header) as? [String: Any],
              ["crit", "jku", "jwk", "x5u", "b64"].allSatisfy({ properties[$0] == nil }) else {
            throw PlanFailure.invalid
        }
        let matches = try decoder.decode(JWKS.self, from: keys).keys.filter { $0.kid == meta.kid }
        guard matches.count == 1, let key = matches.first, key.kty == "RSA",
              key.alg == nil || key.alg == "RS256", key.use == nil || key.use == "sig",
              key.key_ops == nil || key.key_ops == ["verify"],
              let modulus = key.n, modulus.count <= 684, key.e == "AQAB" else { throw PlanFailure.invalid }
        let bytes = try Data(url64: modulus)
        try requirePlan((256...512).contains(bytes.count) && bytes[0] >= 0x80)
        let data = der(0x30, der(2, Data([0]) + bytes) + der(2, Data([1, 0, 1])))
        let attrs = [kSecAttrKeyClass: kSecAttrKeyClassPublic, kSecAttrKeyType: kSecAttrKeyTypeRSA] as CFDictionary
        let signed = Data((parts[0] + "." + parts[1]).utf8)
        let signature = try Data(url64: parts[2])
        guard let publicKey = SecKeyCreateWithData(data as CFData, attrs, nil),
              SecKeyVerifySignature(publicKey, .rsaSignatureMessagePKCS1v15SHA256,
                                    signed as CFData, signature as CFData, nil) else { throw PlanFailure.invalid }

        let payload = try Data(url64: parts[1])
        let claims = try decoder.decode(Claims.self, from: payload)
        let audience = (try JSONSerialization.jsonObject(with: payload) as? [String: Any])?["aud"]
        try requirePlan(audience as? String == client || audience as? [String] == [client])
        try requirePlan(claims.iss == PlanEndpoint.issuer && claims.nonce == nonce &&
                        (claims.azp ?? client) == client && claims.exp > now && claims.iat <= now + 30 &&
                        claims.iat > 0 && claims.exp > claims.iat && (claims.nbf ?? 0) <= now)
        try requirePlan(planOpaque(claims.sub, 255))
        return claims.sub
    }
}
#endif
