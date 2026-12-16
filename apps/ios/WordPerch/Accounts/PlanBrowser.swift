#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW && os(iOS)
import Foundation
import AuthenticationServices
import UIKit

@MainActor
final class SystemSignIn: NSObject, PlanBrowser, ASWebAuthenticationPresentationContextProviding {
    private var session: ASWebAuthenticationSession?
    private var receiver: PlanLoopback?
    private var state: String?
    private var anchor: UIWindow?

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        anchor ?? ASPresentationAnchor()
    }

    func authorize(_ request: PlanAuthorization) async throws -> PlanCode {
        guard state == nil else { throw PlanFailure.invalid }
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            .filter { $0.activationState == .foregroundActive }.compactMap(\.keyWindow)
        guard windows.count == 1 else { throw PlanFailure.unavailable }
        anchor = windows[0]
        state = request.state
        defer {
            state = nil
            session?.cancel()
            session = nil
            receiver = nil
            anchor = nil
        }
        return try await withCheckedThrowingContinuation { continuation in
            do {
                let listener = try PlanLoopback(request, launch: { [weak self] url in
                    guard let self, self.state == request.state else { throw PlanFailure.interrupted }
                    // The provider redirects to the listener. No custom URL scheme handles credentials.
                    let flow = ASWebAuthenticationSession(url: url, callbackURLScheme: nil) { [weak self] _, _ in
                        Task { @MainActor in self?.cancel(state: request.state) }
                    }
                    flow.presentationContextProvider = self
                    flow.prefersEphemeralWebBrowserSession = true
                    self.session = flow
                    if !flow.start() { throw PlanFailure.unavailable }
                }, complete: { result in continuation.resume(with: result) })
                receiver = listener
                listener.start()
            } catch { continuation.resume(throwing: PlanFailure.unavailable) }
        }
    }

    func cancel(state: String) {
        if self.state == state { receiver?.cancel() }
    }
}
#endif
