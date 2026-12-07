import Foundation

@MainActor
final class GlassesLink: ObservableObject {
    @Published private(set) var status = "Disconnected"
    @Published private(set) var running = false
    @Published private(set) var shown = 0
    @Published private(set) var lastInput: String?
    var input: ((String, Int) async -> Void)?
    var refresh: (() -> Void)?
    private let base: URL = {
        #if targetEnvironment(simulator)
        if ProcessInfo.processInfo.arguments.contains("-PerchLocalTestServer") {
            return URL(string:"http://localhost:15390/perch-link/")!
        }
        #endif
        return URL(string:"https://library.wordperch.internal/wordperch/perch-link/")!
    }()
    private var client = UUID().uuidString.lowercased()
    private var monitor: Task<Void, Never>?
    private var sending: Task<Void, Never>?
    private var newest: (Int, [String: Any])?
    private(set) var revision = 0

    private func post(_ path: String, _ id: String, _ values: [String: Any] = [:]) async throws -> [String: Any] {
        var req = URLRequest(url: base.appendingPathComponent(path))
        req.httpMethod = "POST"
        req.timeoutInterval = 12
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: values.merging(["client": id]) { _, id in id })
        let (data, response) = try await URLSession.shared.data(for: req)
        let result = try JSONSerialization.jsonObject(with: data) as? [String: Any] ?? [:]
        let code = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard code == 200 else {
            throw NSError(domain: "PerchLink", code: code, userInfo: [NSLocalizedDescriptionKey: result["error"] as? String ?? "Gateway returned HTTP \(code)."])
        }
        return result
    }

    func start() {
        guard monitor == nil else { return }
        let id = UUID().uuidString.lowercased()
        client = id
        running = true
        revision = 0
        shown = 0
        lastInput = nil
        status = "Connecting to your gateway"
        monitor = Task {
            var cursor = 0
            var opened = false
            while !Task.isCancelled && id == client {
                do {
                    if !opened {
                        _ = try await post("open", id)
                        guard id == client else { return }
                        opened = true
                        status = "Waiting for the Even companion"
                        refresh?()
                    }
                    let state = try await post("host", id, ["after": cursor])
                    guard id == client else { return }
                    shown = state["shown"] as? Int ?? 0
                    status = state["attached"] as? Bool == true ? (shown > 0 ? "Glasses accepted a display update" : "Companion connected") : "Waiting for the Even companion"
                    for event in state["events"] as? [[String: Any]] ?? [] {
                        guard let n = event["id"] as? Int, n > cursor, let action = event["action"] as? String else { continue }
                        cursor = n
                        lastInput = action
                        await input?(action, event["revision"] as? Int ?? 0)
                        guard id == client else { return }
                    }
                } catch {
                    guard !Task.isCancelled && id == client else { return }
                    if (error as NSError).domain == "PerchLink" && (error as NSError).code == 410 {
                        // A fresh session must have a new ID so old peer inputs cannot cross it.
                        stop()
                        start()
                        return
                    }
                    status = error.localizedDescription
                    try? await Task.sleep(for: .seconds(2))
                }
            }
        }
    }

    func stop() {
        let old = client
        client = UUID().uuidString.lowercased()
        monitor?.cancel(); monitor = nil
        sending?.cancel(); sending = nil
        newest = nil
        running = false
        shown = 0
        lastInput = nil
        status = "Disconnected"
        Task { _ = try? await post("close", old) }
    }

    @discardableResult func display(_ frame: [String: Any]) -> Int {
        guard running else { return 0 }
        revision += 1
        newest = (revision, frame)
        guard sending == nil else { return revision }
        let id = client
        sending = Task {
            while let next = newest, id == client && !Task.isCancelled {
                newest = nil
                do { _ = try await post("frame", id, ["revision": next.0, "frame": next.1]) }
                catch {
                    guard id == client && !Task.isCancelled else { return }
                    status = error.localizedDescription
                    if newest == nil { newest = next }
                    try? await Task.sleep(for: .milliseconds(500))
                }
            }
            if id == client { sending = nil }
        }
        return revision
    }
}
