#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW && os(iOS)
import Foundation
import WordPerchUI

final class PersonalAccountHost: NSObject, IosAccountHost {
    @MainActor private lazy var runtime = PlanRuntime(storage: PlanKeychain(), browser: SystemSignIn(),
                                                      transport: PlanHTTP())

    func command(server: String, reader: String, slot: Int32, action: String, choice: String?, reply: IosAccountReply) {
        Task { @MainActor in
            guard let account = try? PlanSlot(server: server, reader: reader, slot: slot) else {
                reply.finish(state: "UNKNOWN", notice: "FAILED", preferredModel: nil, models: nil)
                return
            }
            let result = await runtime.perform(slot: account, action: action, choice: choice)
            let menu = result.models.flatMap { try? JSONEncoder().encode($0) }
            reply.finish(state: result.state, notice: result.notice, preferredModel: result.preferred,
                         models: menu.flatMap { String(data: $0, encoding: .utf8) })
        }
    }
}
#endif
