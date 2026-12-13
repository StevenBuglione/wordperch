// Built separately from WordPerch. No real login, provider traffic or user library.
import CryptoKit
import Foundation
import Security

private func verify(_ value: Bool, line: Int = #line) {
    if !value { fatalError("Failed account check at line \(line)") }
}

private func reject<T>(_ operation: () throws -> T, line: Int = #line) {
    do { _ = try operation() } catch { return }
    fatalError("Expected rejection at line \(line)")
}

private func object(_ value: Any) throws -> Data {
    try JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
}

private func replyHeader(_ request: PlanAuthorization, _ fields: String) -> Data {
    Data("GET /auth/callback?state=\(request.state)&\(fields) HTTP/1.1\r\nHost: 127.0.0.1:4000\r\n\r\n".utf8)
}

@MainActor
private func loopback() async throws {
    let request = try PlanAuthorization(host: "urn:uuid:" + UUID().uuidString, client: nil)
    let code = try request.receive(header: replyHeader(request, "code=test&client_id=local"), port: 4000)
    verify(code.client == "local" && code.form.contains("code_verifier="))
    for fields in ["code=test", "code=test&client_id=dynamic_agent_client", "code=a&client_id=b&state=other",
                   "error=rejected&code=a&client_id=b", "code=a&client_id=b&iss=wrong", "code=a&%63ode=b&client_id=c"] {
        reject { try request.receive(header: replyHeader(request, fields), port: 4000) }
    }
    reject { try request.receive(header: replyHeader(request, "code=a&client_id=b"), port: 4001) }
    let again = try PlanAuthorization(host: request.host, client: "local")
    reject { try again.receive(header: replyHeader(again, "code=a&client_id=other"), port: 4000) }
    reject { try again.receive(header: replyHeader(request, "code=a&client_id=local"), port: 4000) }
    verify(again.nonce != request.nonce && again.verifier != request.verifier && again.state != request.state)
    let login = try again.start(port: 4000).absoluteString
    verify(!login.contains("agent_name_hint") && login.contains("client_id=local"))
    var listener: PlanLoopback?
    var response: Task<Void, Error>?
    let answer: PlanCode = try await withCheckedThrowingContinuation { continuation in
        do {
            listener = try PlanLoopback(request, launch: { url in
                let items = URLComponents(url: url, resolvingAgainstBaseURL: false)!.queryItems!
                func field(_ key: String) -> String { items.first { $0.name == key }!.value! }
                verify(url.host == "auth.openai.com" && field("agent_name_hint") == "WordPerch")
                verify(field("code_challenge") == Data(SHA256.hash(data: Data(request.verifier.utf8))).url64)
                verify(field("code_challenge_method") == "S256")
                verify(!url.absoluteString.contains(request.verifier))
                let redirect = field("redirect_uri")
                verify(redirect.hasPrefix("http://127.0.0.1:") && redirect.hasSuffix("/auth/callback"))
                // Exercise the real socket without opening the provider URL.
                let local = URL(string: redirect + "?state=" + field("state") + "&code=test&client_id=local")!
                response = Task {
                    let client = URLSession(configuration: .ephemeral)
                    defer { client.invalidateAndCancel() }
                    let (data, reply) = try await client.data(from: local)
                    let html = String(decoding: data, as: UTF8.self)
                    verify((reply as? HTTPURLResponse)?.value(forHTTPHeaderField: "Cache-Control") == "no-store")
                    verify(html.contains("replaceState") && !html.contains(request.state))
                }
            }, complete: { result in continuation.resume(with: result) })
            listener?.start()
            Task {
                try? await Task.sleep(nanoseconds: 12_000_000_000)
                listener?.cancel()
            }
        } catch { continuation.resume(throwing: error) }
    }
    verify(answer.client == "local")
    guard let response else { throw PlanFailure.invalid }
    try await response.value
    listener?.cancel()
    print("Verified loopback callback, PKCE, issuer, state and registration binding.")
}
private actor IssueDelay {
    private var pending: CheckedContinuation<Void, Never>?
    func wait() async { await withCheckedContinuation { pending = $0 } }
    var ready: Bool { pending != nil }
    func release() {
        pending?.resume()
        pending = nil
    }
}

private final class Fixture: PlanTransport {
    let key: SecKey
    let keys: Data
    var nonce = ""
    var subject = "reader"
    var plan = true
    var lostResponse = false
    var revoke = "ok"
    var calls = [PlanEndpoint]()
    var catalog = """
        {"models":[{"slug":"native-atlas","display_name":"Atlas","visibility":"list"},
                   {"slug":"invisible","display_name":"Private","visibility":"hide"},
                   {"slug":"native-birch","display_name":"Birch","visibility":"list"}]}
        """
    var catalogError: PlanListError?
    var delay: IssueDelay?

    init() throws {
        let params = [kSecAttrKeyType as String: kSecAttrKeyTypeRSA as Any, kSecAttrKeySizeInBits as String: 2048]
        key = SecKeyCreateRandomKey(params as CFDictionary, nil)!
        let raw = SecKeyCopyExternalRepresentation(SecKeyCopyPublicKey(key)!, nil)! as Data
        verify(raw.count == 270)
        let modulus = Data(raw[9..<265]).url64
        keys = try object(["keys": [["kid":"test", "kty":"RSA", "alg":"RS256", "use":"sig", "e":"AQAB", "n":modulus]]])
    }

    func token(_ fields: [String: Any] = [:], _ header: [String: Any] = [:]) throws -> String {
        let meta: [String: Any] = ["kid":"test", "alg":"RS256"]
        let payload: [String: Any] = ["iss":PlanEndpoint.issuer, "sub":subject, "nonce":nonce,
                                      "aud":"local", "exp":2000, "iat":990]
        let data = try object(meta.merging(header) { _, b in b }).url64 + "." +
            object(payload.merging(fields) { _, b in b }).url64
        let signature = SecKeyCreateSignature(key, .rsaSignatureMessagePKCS1v15SHA256,
                                               Data(data.utf8) as CFData, nil)! as Data
        return data + "." + signature.url64
    }

    func listModels(access: String) async throws -> Data {
        verify(access == "fixture")
        verify(PlanEndpoint.models.url.absoluteString == "https://api.openai.com/v1/models")
        calls.append(.models)
        if let catalogError { throw catalogError }
        return Data(catalog.utf8)
    }

    func send(_ endpoint: PlanEndpoint, body: String?) async throws -> Data {
        calls.append(endpoint)
        switch endpoint {
        case .models: throw PlanFailure.invalid
        case .keys:
            verify(body == nil)
            return keys
        case .token:
            verify(body?.contains("client_id=local") == true)
            await delay?.wait()
            if lostResponse { throw PlanFailure.unavailable }
            return try object(["access_token":"fixture", "refresh_token":"reset", "id_token": token(),
                               "token_type":"Bearer", "expires_in":120,
                               "scope": plan ? "resource.invoke chatgpt.tokens.use.direct" : "openid profile"])
        case .revoke:
            verify(body == "token=reset&token_type_hint=refresh_token&client_id=local")
            if revoke == "retry" { revoke = "ok"; throw PlanFailure.unavailable }
            if revoke == "malformed" { return Data([1]) }
            if revoke == "offline" { throw PlanFailure.unavailable }
            return Data()
        }
    }
}

@MainActor private final class SampleBrowser: PlanBrowser {
    let fixture: Fixture
    var returning = false
    var cancelOnOpen = false
    init(_ fixture: Fixture) { self.fixture = fixture }
    func authorize(_ request: PlanAuthorization) async throws -> PlanCode {
        fixture.nonce = request.nonce
        returning = request.savedClient != nil
        if cancelOnOpen { throw PlanFailure.interrupted }
        return try request.receive(header: replyHeader(request, "code=example&client_id=local"), port: 4000)
    }
    func cancel(state: String) {}
}

private final class Store: PlanStorage {
    var slots = [String:PlanRecord]()
    var locked = false
    var full = false
    var rejectCredentials = false
    var rejectRemoval = false
    func host() -> String { "urn:uuid:" + UUID().uuidString }
    func read(_ slot: PlanSlot) throws -> PlanRecord? {
        guard !locked else { throw PlanFailure.storage }
        return slots[slot.id]
    }
    func save(_ record: PlanRecord, in slot: PlanSlot) throws {
        guard !full, !rejectCredentials || record.session == nil else { throw PlanFailure.storage }
        if rejectRemoval && record.session == nil { throw PlanFailure.storage }
        slots[slot.id] = record
    }
}

private func claims(_ fixture: Fixture) throws {
    fixture.nonce = try planRandom()
    func verifyToken(_ token: String) throws -> String {
        try PlanIdentity.subject(token: token, client: "local", nonce: fixture.nonce, keys: fixture.keys, now: 1000)
    }
    verify(try verifyToken(fixture.token()) == "reader")
    for altered in [["sub":""], ["iss":"https://wrong.invalid"], ["aud":"unknown"], ["nonce":"other"],
                    ["exp":1000], ["iat":1200], ["azp":"unknown"], ["nbf":1100], ["aud":["local","other"]]] as [[String:Any]] {
        reject { try verifyToken(fixture.token(altered)) }
    }
    for altered in [["alg":"none"], ["kid":"missing"], ["jku":"https://wrong.invalid"]] {
        reject { try verifyToken(fixture.token([:], altered)) }
    }
    let first = try fixture.token().split(separator: ".")
    let second = try fixture.token(["sub":"other"]).split(separator: ".")
    reject { try verifyToken("\(first[0]).\(second[1]).\(first[2])") }
    print("Verified signed identity and rejected substituted, expired or misdirected tokens.")
}

@MainActor
private func lifecycle() async throws {
    let fixture = try Fixture()
    try claims(fixture)
    let browser = SampleBrowser(fixture)
    let store = Store()
    func manager() -> PlanRuntime {
        PlanRuntime(storage: store, browser: browser, transport: fixture, now: { 1000 })
    }
    let endpoint = "https://reader.invalid"
    let account = try PlanSlot(server: endpoint, reader: "reader", slot: 0)
    let other = try PlanSlot(server: endpoint, reader: "other", slot: 0)
    verify(account != other)
    verify(account != (try PlanSlot(server: endpoint, reader: "reader", slot: 1)))
    verify(account != (try PlanSlot(server: endpoint + "/another", reader: "reader", slot: 0)))
    reject { try PlanSlot(server: "http://insecure.invalid", reader: "reader", slot: 0) }
    reject { try PlanSlot(server: endpoint, reader: "reader", slot: 3) }
    var runtime = manager()
    verify(await runtime.perform(slot: account, action: "STATUS") == PlanResult("SIGNED_OUT"))
    verify(fixture.calls.isEmpty && store.slots.isEmpty)
    browser.cancelOnOpen = true
    verify(await runtime.perform(slot: account, action: "CONNECT") == PlanResult("SIGNED_OUT","CANCELLED"))
    verify(fixture.calls.isEmpty)
    browser.cancelOnOpen = false
    verify(await runtime.perform(slot: account, action: "CONNECT") == PlanResult("PLAN","FIRST_PLAN"))
    verify(!browser.returning)
    runtime = manager()
    verify(await runtime.perform(slot: account, action: "STATUS") == PlanResult("PLAN"))
    verify(await runtime.perform(slot: other, action: "STATUS") == PlanResult("SIGNED_OUT"))
    verify(await runtime.perform(slot: account, action: "CONNECT") == PlanResult("PLAN"))
    verify(fixture.calls == [.token, .keys])
    fixture.revoke = "retry"
    verify(await runtime.perform(slot: account, action: "REVOKE") == PlanResult("SIGNED_OUT","REVOKED"))
    verify(fixture.calls == [.token,.keys,.revoke,.revoke])
    verify(store.slots[account.id]?.session == nil && store.slots[account.id]?.client == "local")
    fixture.subject = "wrong"
    verify(await runtime.perform(slot: account, action: "CONNECT") == PlanResult("SIGNED_OUT","FAILED"))
    verify(browser.returning && fixture.calls.last == .revoke)
    verify(store.slots[account.id]?.subject == "reader")
    fixture.subject = "reader"
    fixture.plan = false
    verify(await runtime.perform(slot: account, action: "CONNECT") == PlanResult("IDENTITY"))
    fixture.revoke = "offline"
    verify(await runtime.perform(slot: account, action: "REVOKE") == PlanResult("SIGNED_OUT","CHECK_CHATGPT"))
    verify(store.slots[account.id]?.session == nil)
    runtime = manager()
    let calls = fixture.calls
    for command in ["STATUS", "CONNECT", "STATUS"] {
        verify(await runtime.perform(slot: account, action: command) == PlanResult("SIGNED_OUT","CHECK_CHATGPT"))
    }
    verify(await runtime.perform(slot: account, action: "ACKNOWLEDGE") == PlanResult("SIGNED_OUT"))
    verify(fixture.calls == calls)
    store.locked = true
    verify(await runtime.perform(slot: account, action: "STATUS") == PlanResult("UNKNOWN","FAILED"))
    store.locked = false
    fixture.plan = true
    verify(await runtime.perform(slot: account, action: "CONNECT") == PlanResult("PLAN"))
    fixture.revoke = "ok"
    _ = await runtime.perform(slot: account, action: "REVOKE")
    fixture.revoke = "malformed"
    store.full = true
    let count = fixture.calls.count
    verify(await runtime.perform(slot: account, action: "CONNECT") == PlanResult("SIGNED_OUT","FAILED"))
    verify(fixture.calls.count == count)
    store.full = false
    store.rejectCredentials = true
    verify(await runtime.perform(slot: account, action: "CONNECT") == PlanResult("SIGNED_OUT","CHECK_CHATGPT"))
    verify(store.slots[account.id]?.session == nil && fixture.calls.last == .revoke)
    verify(await runtime.perform(slot: account, action: "ACKNOWLEDGE") == PlanResult("SIGNED_OUT"))
    store.rejectCredentials = false
    fixture.revoke = "ok"
    let delay = IssueDelay()
    fixture.delay = delay
    fixture.calls.removeAll()
    let connect = Task { await runtime.perform(slot: account, action: "CONNECT") }
    for _ in 0..<500 {
        if await delay.ready { break }
        try await Task.sleep(nanoseconds: 5_000_000)
    }
    verify(await delay.ready)
    verify(store.slots[account.id]?.needsReview == true)
    verify(await runtime.perform(slot: other, action: "CONNECT") == PlanResult("SIGNED_OUT","BUSY"))
    _ = await runtime.perform(slot: account, action: "CANCEL")
    await delay.release()
    verify(await connect.value == PlanResult("SIGNED_OUT","REVOKED"))
    verify(fixture.calls == [.token, .revoke] && store.slots[account.id]?.session == nil)
    print("Verified independent account slots, restart, failed storage, logout and cancellation during exchange.")
}

@MainActor
private func interruptedSessions() async throws {
    let fixture = try Fixture()
    let store = Store()
    let browser = SampleBrowser(fixture)
    let slot = try PlanSlot(server: "https://reader.invalid", reader: "demo", slot: 2)
    func run(_ command: String, at instant: Int64 = 1000) async -> PlanResult {
        let next = PlanRuntime(storage: store, browser: browser, transport: fixture, now: { instant })
        return await next.perform(slot: slot, action: command)
    }
    fixture.lostResponse = true
    for command in ["CONNECT", "STATUS", "CONNECT"] {
        verify(await run(command) == PlanResult("SIGNED_OUT","CHECK_CHATGPT"))
    }
    verify(fixture.calls == [.token] && store.slots[slot.id]?.client == nil)
    verify(await run("ACKNOWLEDGE") == PlanResult("SIGNED_OUT"))
    fixture.lostResponse = false
    fixture.plan = false
    verify(await run("CONNECT") == PlanResult("IDENTITY"))
    verify(!browser.returning)
    verify(await run("REVOKE") == PlanResult("SIGNED_OUT","REVOKED"))
    fixture.plan = true
    verify(await run("CONNECT") == PlanResult("PLAN","FIRST_PLAN"))
    verify(browser.returning)
    fixture.calls.removeAll()
    verify(await run("STATUS", at: 1119) == PlanResult("PLAN"))
    verify(await run("STATUS", at: 1120) == PlanResult("EXPIRED"))
    verify(await run("CONNECT", at: 1120) == PlanResult("EXPIRED"))
    verify(fixture.calls.isEmpty)
    store.rejectRemoval = true
    verify(await run("REVOKE") == PlanResult("EXPIRED","CHECK_CHATGPT"))
    verify(await run("STATUS") == PlanResult("EXPIRED","CHECK_CHATGPT"))
    verify(await run("CONNECT") == PlanResult("EXPIRED","CHECK_CHATGPT"))
    verify(store.slots[slot.id]?.session?.access == "")
    verify(store.slots[slot.id]?.session?.plan == false)
    verify(store.slots[slot.id]?.closing == true && fixture.calls == [.revoke])
    store.rejectRemoval = false
    verify(await run("REVOKE") == PlanResult("SIGNED_OUT","REVOKED"))
    verify(store.slots[slot.id]?.session == nil && store.slots[slot.id]?.hasPlanHistory == true)
    print("Verified lost exchange, plan upgrade, expiry and interrupted sign-out across restarts.")
}

@MainActor
private func modelSelection() async throws {
    let fixture = try Fixture()
    let store = Store()
    let browser = SampleBrowser(fixture)
    var instant: Int64 = 1000
    let a = try PlanSlot(server: "https://reader.invalid", reader: "demo", slot: 0)
    let b = try PlanSlot(server: "https://reader.invalid", reader: "demo", slot: 1)
    let runtime = PlanRuntime(storage: store, browser: browser, transport: fixture, now: { instant })
    func run(_ action: String, _ choice: String? = nil, slot: PlanSlot = a) async -> PlanResult {
        await runtime.perform(slot: slot, action: action, choice: choice)
    }
    func list() async throws -> PlanMenu {
        guard let menu = await run("LIST_MODELS").models else { throw PlanFailure.invalid }
        return menu
    }
    verify(await run("LIST_MODELS").models == nil)
    verify(fixture.calls.isEmpty)
    verify(await run("CONNECT").state == "PLAN")
    verify(await run("CONNECT", slot: b).state == "PLAN")
    fixture.calls.removeAll()
    let menu = try await list()
    verify(menu.rows.map { $0.title } == ["Atlas", "Birch"])
    let encoded = String(decoding: try JSONEncoder().encode(menu), as: UTF8.self)
    verify(!encoded.contains("native-") && !encoded.contains("Private") && !encoded.contains("fixture"))
    verify(await run("PREFER_MODEL", menu.rows[1].choice, slot: b).notice == "MODEL_LIST_CHANGED")
    let fresh = try await list()
    verify(await run("PREFER_MODEL", fresh.rows[1].choice).notice == "MODEL_SAVED")
    verify(await run("PREFER_MODEL", fresh.rows[0].choice).notice == "MODEL_LIST_CHANGED")
    verify(await run("STATUS").preferred == "Birch")
    verify(await run("STATUS", slot: b).preferred == nil)
    verify(fixture.calls == [.models, .models])
    verify(try await list().rows[1].selected)
    let valid = fixture.catalog
    fixture.catalog = #"{"models":[]}"#
    let unavailable = try await list()
    verify(unavailable.rows.isEmpty && store.slots[a.id]?.preferred?.slug == "native-birch")
    fixture.catalogError = .limit
    verify(await run("LIST_MODELS").notice == "MODEL_LIMIT")
    let beforeClear = fixture.calls
    verify(await run("CLEAR_MODEL").notice == "MODEL_CLEARED")
    verify(fixture.calls == beforeClear)
    fixture.catalogError = nil
    for name in ["Atlas", "fixture", "https://unsafe.invalid"] {
        fixture.catalog = valid.replacingOccurrences(of: "Birch", with: name)
        verify(await run("LIST_MODELS").notice == "MODEL_LIST_FAILED")
    }
    fixture.catalog = valid
    fixture.catalogError = .limit
    verify(await run("LIST_MODELS").notice == "MODEL_LIMIT")
    fixture.catalogError = .permission
    verify(await run("LIST_MODELS").notice == "MODEL_ACCESS")
    fixture.catalogError = .unauthorized
    verify(await run("LIST_MODELS") == PlanResult("SIGNED_OUT", "REVOKED"))
    verify(fixture.calls.suffix(2) == [.models, .revoke])
    instant = 1120
    fixture.calls.removeAll()
    verify(await run("LIST_MODELS", slot: b).state == "EXPIRED")
    verify(fixture.calls.isEmpty)
    print("Verified native model order, selection, revision, isolation, availability and provider failures.")
}

#if targetEnvironment(simulator)
// This app has its own identifier on a disposable simulator. No device sign-in or credentials.
@MainActor
private func nativeStorage(stage: String) async throws {
    let slot = try PlanSlot(server: "https://demo.invalid", reader: "fixture", slot: 1)
    let store = PlanKeychain()
    let host: String
    do { host = try store.host() }
    catch {
        print("Account checks failed while opening the simulator Keychain.")
        throw error
    }
    let fixture = try Fixture()
    let browser = SampleBrowser(fixture)
    let engine = PlanRuntime(storage: store, browser: browser, transport: fixture, now: { 1000 })
    switch stage {
    case "create":
        try await loopback()
        verify(try store.read(slot) == nil)
        verify(await engine.perform(slot: slot, action: "CONNECT") == PlanResult("PLAN","FIRST_PLAN"))
        verify(try store.read(slot)?.session?.plan == true)
        let offered = await engine.perform(slot: slot, action: "LIST_MODELS")
        guard let menu = offered.models else { throw PlanFailure.invalid }
        verify(menu.rows.map { $0.title } == ["Atlas", "Birch"])
        verify(await engine.perform(slot: slot, action: "PREFER_MODEL", choice: menu.rows[1].choice)
               == PlanResult("PLAN", "MODEL_SAVED", preferred: "Birch"))
        verify(try store.read(slot)?.preferred?.slug == "native-birch")
        verify(fixture.calls == [.token, .keys, .models])
        UserDefaults.standard.set(Data(SHA256.hash(data: Data(host.utf8))), forKey: "host-check")
        UserDefaults.standard.synchronize()
    case "resume":
        verify(UserDefaults.standard.data(forKey: "host-check") == Data(SHA256.hash(data: Data(host.utf8))))
        verify(await engine.perform(slot: slot, action: "STATUS") == PlanResult("PLAN", preferred: "Birch"))
        verify(fixture.calls.isEmpty)
        verify(await engine.perform(slot: slot, action: "REVOKE") == PlanResult("SIGNED_OUT","REVOKED"))
        verify(fixture.calls == [.revoke])
    case "cleared":
        let entry = try store.read(slot)
        verify(entry?.preferred == nil && entry?.modelRevision == nil)
        verify(entry?.session == nil && entry?.client == "local" && entry?.subject == "reader")
        verify(await engine.perform(slot: slot, action: "STATUS") == PlanResult("SIGNED_OUT"))
        verify(fixture.calls.isEmpty)
    default: throw PlanFailure.invalid
    }
    print("Keychain check passed for \(stage).")
}
#endif

@main
private enum AccountChecks {
    @MainActor static func main() async {
        do {
            #if targetEnvironment(simulator)
            try await nativeStorage(stage: CommandLine.arguments.last ?? "")
            #else
            try await loopback()
            try await lifecycle()
            try await interruptedSessions()
            try await modelSelection()
            #endif
            print("Account checks passed.")
        } catch {
            print("Account checks failed.", String(describing: error as? PlanFailure))
            exit(1)
        }
    }
}
