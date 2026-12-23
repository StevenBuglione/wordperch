import AppIntents
import CoreSpotlight
import Flutter
import UniformTypeIdentifiers

final class LibraryShelf {
  private static let changed = Notification.Name("wordperch.shelf.open")
  private static let domain = "books"
  private static var waiting: String?
  private let channel: FlutterMethodChannel

  static func open(_ book: String) {
    waiting = book
    NotificationCenter.default.post(name: changed, object: nil)
  }

  static func open(_ activity: NSUserActivity) -> Bool {
    guard activity.activityType == CSSearchableItemActionType,
          let book = activity.userInfo?[CSSearchableItemActivityIdentifier] as? String else { return false }
    open(book)
    return true
  }

  static func hide() {
    index([])
  }

  init(_ messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "wordperch/shelf", binaryMessenger: messenger)
    channel.setMethodCallHandler { call, reply in
      switch call.method {
      case "index":
        guard let books = call.arguments as? [[String: Any]] else {
          reply(FlutterError(code: "invalid_shelf", message: nil, details: nil))
          return
        }
        Self.index(LockBridge.guarding ? [] : books.compactMap(Self.item))
        reply(nil)
      case "clear":
        Self.waiting = nil
        Self.index([])
        reply(nil)
      case "take":
        reply(Self.waiting)
        Self.waiting = nil
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
    NotificationCenter.default.addObserver(forName: Self.changed, object: nil, queue: .main) { [weak self] _ in
      self?.channel.invokeMethod("open", arguments: nil)
    }
  }

  private static func item(_ book: [String: Any]) -> CSSearchableItem? {
    guard let id = book["id"] as? String, let title = book["title"] as? String else { return nil }
    let details = CSSearchableItemAttributeSet(contentType: .content)
    details.title = title
    details.contentDescription = book["author"] as? String
    details.thumbnailData = (book["cover"] as? FlutterStandardTypedData)?.data
    return CSSearchableItem(uniqueIdentifier: id, domainIdentifier: domain, attributeSet: details)
  }

  private static func index(_ items: [CSSearchableItem]) {
    let shelf = CSSearchableIndex.default()
    shelf.deleteSearchableItems(withDomainIdentifiers: [domain]) { _ in
      if !items.isEmpty { shelf.indexSearchableItems(items) }
    }
  }
}

struct ContinueReading: AppIntent {
  static let title: LocalizedStringResource = "Continue Reading"
  static let description = IntentDescription("Open the book you’re reading at your place.")
  static let openAppWhenRun = true

  @MainActor
  func perform() async throws -> some IntentResult {
    LibraryShelf.open("")
    return .result()
  }
}

struct ReaderShortcuts: AppShortcutsProvider {
  static var appShortcuts: [AppShortcut] {
    AppShortcut(
      intent: ContinueReading(),
      phrases: ["Continue reading in \(.applicationName)", "Open my book in \(.applicationName)"],
      shortTitle: "Continue Reading",
      systemImageName: "book")
  }
}
