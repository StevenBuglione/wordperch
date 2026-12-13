#if DEBUG && WORDPERCH_ACCOUNT_PREVIEW
import Foundation

enum PlanListError: Error { case limit, permission, unauthorized }

struct PlanPreference: Codable, Equatable {
    let slug, title: String
}

/// Only display labels and short-lived choices cross the native bridge.
struct PlanMenu: Encodable, Equatable {
    struct Row: Encodable, Equatable {
        let title, choice: String
        let selected: Bool
    }
    let rows: [Row]
}

struct PlanOptions {
    private struct Response: Decodable {
        struct Model: Decodable {
            let visibility, slug, display_name: String?
        }
        let models: [Model]
    }
    let menu: PlanMenu
    private let slot: PlanSlot
    private let revision: String?
    private let expires: ContinuousClock.Instant
    private let choices: [String: PlanPreference]

    init(data: Data, slot: PlanSlot, record: PlanRecord) throws {
        let models = try JSONDecoder().decode(Response.self, from: data).models.filter { $0.visibility == "list" }
        try requirePlan(models.count <= 64)
        var slugs = Set<String>()
        var labels = Set<String>()
        var options = [String: PlanPreference]()
        var rows = [PlanMenu.Row]()
        for model in models {
            guard let slug = model.slug, let title = model.display_name,
                  (1...160).contains(slug.utf8.count),
                  slug.range(of: "[^a-zA-Z0-9_./:-]", options: .regularExpression) == nil,
                  (1...140).contains(title.utf16.count), title == title.trimmingCharacters(in: .whitespacesAndNewlines),
                  title.rangeOfCharacter(from: .controlCharacters.union(.newlines)
                    .union(CharacterSet(charactersIn: "@<>:/\\"))) == nil,
                  title != record.session?.access, title != record.session?.refresh,
                  slugs.insert(slug).inserted, labels.insert(title.lowercased()).inserted else {
                throw PlanFailure.invalid
            }
            let key = try planRandom()
            rows.append(PlanMenu.Row(title: title, choice: key, selected: record.preferred?.slug == slug))
            options[key] = PlanPreference(slug: slug, title: title)
        }
        self.slot = slot
        revision = record.modelRevision
        expires = ContinuousClock.now.advanced(by: .seconds(300))
        choices = options
        menu = PlanMenu(rows: rows)
    }

    func resolve(_ key: String, slot: PlanSlot, record: PlanRecord) throws -> PlanPreference {
        try requirePlan(slot == self.slot && revision == record.modelRevision && ContinuousClock.now < expires)
        guard let selected = choices[key] else { throw PlanFailure.invalid }
        return selected
    }
}
#endif
