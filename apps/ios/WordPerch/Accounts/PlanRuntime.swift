#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW
import Foundation

@MainActor
protocol PlanBrowser: AnyObject {
    func authorize(_ request: PlanAuthorization) async throws -> PlanCode
    func cancel(state: String)
}

struct PlanResult: Equatable {
    let state, notice: String
    init(_ state: String, _ notice: String = "NONE") {
        self.state = state
        self.notice = notice
    }
}

/// Serialize mutations across all scenes. The browser and network can suspend, so an explicit
/// operation remains active until cleanup has finished. Status never refreshes or sends a token.
actor PlanRuntime {
    private let storage: PlanStorage
    private let browser: PlanBrowser
    private let transport: PlanTransport
    private let now: () -> Int64
    private var operation: (slot: PlanSlot, state: String?, cancelled: Bool)?

    init(storage: PlanStorage, browser: PlanBrowser, transport: PlanTransport,
         now: @escaping () -> Int64 = { Int64(Date().timeIntervalSince1970) }) {
        self.storage = storage
        self.browser = browser
        self.transport = transport
        self.now = now
    }

    private func result(_ slot: PlanSlot, _ notice: String = "NONE") -> PlanResult {
        do {
            guard let saved = try storage.read(slot) else { return PlanResult("SIGNED_OUT", notice) }
            if saved.needsReview { return PlanResult("SIGNED_OUT", "CHECK_CHATGPT") }
            guard let session = saved.session else { return PlanResult("SIGNED_OUT", notice) }
            try requirePlan(saved.client != nil && saved.subject != nil)
            if saved.closing || session.expires <= now() { return PlanResult("EXPIRED", notice) }
            return PlanResult(session.plan ? "PLAN" : "IDENTITY", notice)
        } catch { return PlanResult("UNKNOWN", "FAILED") }
    }

    func perform(slot: PlanSlot, action: String) async -> PlanResult {
        if action == "STATUS" { return result(slot) }
        if action == "CANCEL" {
            if operation?.slot == slot, let state = operation?.state {
                operation?.cancelled = true
                await browser.cancel(state: state)
            }
            return result(slot, "CANCELLED")
        }
        guard operation == nil else { return result(slot, "BUSY") }
        operation = (slot, nil, false)
        defer { operation = nil }
        do {
            let previous = try storage.read(slot)
            if var pending = previous, pending.needsReview {
                if action == "ACKNOWLEDGE", pending.session == nil {
                    pending.needsReview = false
                    try storage.save(pending, in: slot)
                }
                return result(slot)
            }
            if action == "REVOKE", var saved = previous, let client = saved.client, let session = saved.session {
                // Interrupted sign-out must never look like a ready account after a restart.
                saved.closing = true
                try storage.save(saved, in: slot)
                let confirmed = await revoke(client: client, refresh: session.refresh)
                saved.session = nil
                saved.closing = false
                saved.needsReview = !confirmed
                try storage.save(saved, in: slot)
                return result(slot, confirmed ? "REVOKED" : "CHECK_CHATGPT")
            }
            guard action == "CONNECT" else { return result(slot, "FAILED") }
            guard previous?.session == nil else { return result(slot) }
            let request = try PlanAuthorization(host: storage.host(), client: previous?.client)
            operation?.state = request.state
            let auth = try await browser.authorize(request)
            if operation?.cancelled == true { return result(slot, "CANCELLED") }
            // Persist a caution before the single-use exchange. A crash or a missing response
            // can leave a grant at the provider even if no credentials reached Keychain.
            var pending = previous ?? PlanRecord(client: nil, subject: nil, session: nil)
            pending.needsReview = true
            try storage.save(pending, in: slot)
            return await exchange(request, auth, pending, slot)
        } catch PlanFailure.interrupted { return result(slot, "CANCELLED") }
        catch { return result(slot, operation?.cancelled == true ? "CANCELLED" : "FAILED") }
    }

    private func exchange(_ request: PlanAuthorization, _ auth: PlanCode,
                          _ previous: PlanRecord, _ slot: PlanSlot) async -> PlanResult {
        var refresh: String?
        do {
            // Never replay an exchange, even when its response is missing.
            let bytes = try await transport.send(.token, body: auth.form)
            struct Issued: Decodable { let refresh_token: String? }
            refresh = try JSONDecoder().decode(Issued.self, from: bytes).refresh_token
            let tokens = try JSONDecoder().decode(PlanTokens.self, from: bytes)
            try requirePlan(operation?.cancelled == false)
            let keys = try await transport.send(.keys, body: nil)
            try requirePlan(operation?.cancelled == false)
            let subject = try PlanIdentity.subject(token: tokens.id_token, client: auth.client,
                                                   nonce: request.nonce, keys: keys, now: now())
            try requirePlan((previous.client == nil && previous.subject == nil) ||
                            (previous.client == auth.client && previous.subject == subject))
            let session = try tokens.session(now: now())
            let firstGrant = session.plan && !previous.hasPlanHistory
            let record = PlanRecord(client: auth.client, subject: subject, session: session,
                                    hasPlanHistory: session.plan || previous.hasPlanHistory)
            try storage.save(record, in: slot)
            return result(slot, firstGrant ? "FIRST_PLAN" : "NONE")
        } catch {
            // A failed validation, storage error or cancellation after exchange can still leave
            // a grant. Only the newly received refresh token may be used for cleanup.
            let confirmed = await revoke(client: auth.client, refresh: refresh)
            if !confirmed { return result(slot, "CHECK_CHATGPT") }
            var restored = previous
            restored.needsReview = false
            do { try storage.save(restored, in: slot) }
            catch { return result(slot, "FAILED") }
            return result(slot, operation?.cancelled == true ? "REVOKED" : "FAILED")
        }
    }

    private func revoke(client: String, refresh: String?) async -> Bool {
        guard let token = refresh, planOpaque(token, 8192),
              let form = try? planForm([("token", token), ("token_type_hint", "refresh_token"),
                                        ("client_id", client)]) else { return false }
        do {
            return try await transport.send(.revoke, body: form).isEmpty
        } catch PlanFailure.unavailable {
            // The documented revocation call is idempotent. One bounded retry on transport/5xx only.
            try? await Task.sleep(nanoseconds: 500_000_000)
            return (try? await transport.send(.revoke, body: form).isEmpty) == true
        } catch { return false }
    }
}
#endif
