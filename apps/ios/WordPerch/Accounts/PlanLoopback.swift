#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW
import Foundation
import Network

/// One IPv4 loopback port per attempt. A late network or browser callback cannot complete
/// the next attempt. The local page never receives any reader data or provider responses.
@MainActor
final class PlanLoopback {
    private let attempt: PlanAuthorization
    private let listener: NWListener
    private let launch: (URL) throws -> Void
    private let complete: (Result<PlanCode, Error>) -> Void
    private var connection: NWConnection?
    private var ended = false
    private var started = false
    private var launched = false
    private var timeout: Task<Void, Never>?

    init(_ attempt: PlanAuthorization, launch: @escaping (URL) throws -> Void,
         complete: @escaping (Result<PlanCode, Error>) -> Void) throws {
        self.attempt = attempt
        self.launch = launch
        self.complete = complete
        let params = NWParameters.tcp
        params.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
        params.requiredInterfaceType = .loopback
        listener = try NWListener(using: params)
    }

    func start() {
        guard !started && !ended else { return }
        started = true
        listener.stateUpdateHandler = { [weak self] state in
            Task { @MainActor in
                guard let self, !self.ended else { return }
                switch state {
                case .ready:
                    guard let port = self.listener.port?.rawValue else { return self.finish(.failure(PlanFailure.invalid)) }
                    guard !self.launched else { return }
                    self.launched = true
                    do { try self.launch(self.attempt.start(port: port)) }
                    catch { self.finish(.failure(PlanFailure.unavailable)) }
                case .failed, .cancelled: self.finish(.failure(PlanFailure.unavailable))
                default: break
                }
            }
        }
        listener.newConnectionHandler = { [weak self] connection in
            Task { @MainActor in
                guard let self, !self.ended, self.connection == nil,
                      case let .hostPort(.ipv4(address), _) = connection.endpoint,
                      address == IPv4Address.loopback else { return connection.cancel() }
                self.connection = connection
                connection.start(queue: .main)
                self.receive(connection, Data())
            }
        }
        timeout = Task { [weak self] in
            do { try await Task.sleep(nanoseconds: 180_000_000_000) } catch { return }
            self?.finish(.failure(PlanFailure.interrupted))
        }
        listener.start(queue: .main)
    }

    private func receive(_ connection: NWConnection, _ buffer: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 16384 - buffer.count) {
            [weak self] bytes, _, closed, error in
            Task { @MainActor in
                guard let self, !self.ended else { return }
                guard let bytes, !bytes.isEmpty, error == nil, let port = self.listener.port?.rawValue else {
                    return self.finish(.failure(PlanFailure.invalid))
                }
                let header = buffer + bytes
                guard header.range(of: Data("\r\n\r\n".utf8)) != nil else {
                    if closed || header.count >= 16384 { return self.finish(.failure(PlanFailure.invalid)) }
                    return self.receive(connection, header)
                }
                let answer = Result { try self.attempt.receive(header: header, port: port) }
                guard let proof = try? planRandom() else { return self.finish(.failure(PlanFailure.unavailable)) }
                let page = "<!doctype html><meta charset=utf-8><title>WordPerch</title>" +
                    "<script nonce=\"\(proof)\">history.replaceState(null,'',location.pathname)</script>" +
                    "Return to WordPerch to check your sign-in."
                let reply = [
                    "HTTP/1.1 200 OK", "Cache-Control: no-store", "Connection: close",
                    "Content-Type: text/html; charset=utf-8", "Referrer-Policy: no-referrer",
                    "Content-Security-Policy: default-src 'none'; script-src 'nonce-\(proof)'; frame-ancestors 'none'",
                    "Content-Length: \(page.utf8.count)", "", page
                ].joined(separator: "\r\n")
                connection.send(content: Data(reply.utf8), completion: .contentProcessed { [weak self] _ in
                    Task { @MainActor in self?.finish(answer) }
                })
            }
        }
    }

    func cancel() { finish(.failure(PlanFailure.interrupted)) }

    private func finish(_ result: Result<PlanCode, Error>) {
        guard !ended else { return }
        ended = true
        timeout?.cancel()
        connection?.cancel()
        listener.cancel()
        complete(result)
    }
}
#endif
