import XCTest

private struct Order: Decodable {
  let number: Int
  let act: String
  let words: String?
  let held: [String]?
  let x: Double?
  let y: Double?
}

private struct Seen: Encodable {
  let kind: UInt
  let label: String
  let value: String
  let hint: String
  let frame: [Double]
  let focused: Bool
  let enabled: Bool
}

private struct Told: Encodable {
  let number: Int
  let seen: [Seen]
  let trouble: String?
}

final class TabletHands: XCTestCase {
  private let desk = URL(fileURLWithPath: ProcessInfo.processInfo.environment["DESK"]!)
  private let app = XCUIApplication(bundleIdentifier: "com.wordperch.app")
  private let keys: [String: XCUIKeyboardKey] = [
    "escape": .escape, "tab": .tab, "return": .return, "left": .leftArrow, "right": .rightArrow, "up": .upArrow,
    "down": .downArrow, "home": .home, "pageDown": .pageDown, "pageUp": .pageUp,
  ]
  private let held: [String: XCUIElement.KeyModifierFlags] = [
    "command": .command, "shift": .shift, "control": .control, "option": .option,
  ]
  private let turns: [String: UIDeviceOrientation] = ["portrait": .portrait, "landscape": .landscapeLeft]

  func testFollowOrders() throws {
    executionTimeAllowance = 3000
    app.launch()
    var last = 0
    while true {
      RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
      guard let asked = try? Data(contentsOf: desk.appendingPathComponent("asked.json")),
        let order = try? JSONDecoder().decode(Order.self, from: asked), order.number != last
      else { continue }
      last = order.number
      if order.act == "end" { return }
      var seen: [Seen] = [], trouble: String?
      do {
        try follow(order)
        if order.act == "see" { collect(try app.snapshot(), into: &seen) }
      } catch {
        trouble = "\(error)"
      }
      let part = desk.appendingPathComponent("told.part")
      try JSONEncoder().encode(Told(number: last, seen: seen, trouble: trouble)).write(to: part)
      _ = try FileManager.default.replaceItemAt(desk.appendingPathComponent("told.json"), withItemAt: part)
    }
  }

  private func follow(_ order: Order) throws {
    let words = order.words ?? ""
    switch order.act {
    case "tap":
      app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: order.x!, dy: order.y!)).tap()
    case "key":
      let flags = (order.held ?? []).reduce(into: XCUIElement.KeyModifierFlags()) { $0.insert(held[$1]!) }
      if let key = keys[words] { app.typeKey(key, modifierFlags: flags) } else { app.typeKey(words, modifierFlags: flags) }
    case "turn":
      XCUIDevice.shared.orientation = turns[words]!
    case "picture":
      try XCUIScreen.main.screenshot().pngRepresentation.write(to: desk.appendingPathComponent("\(words).png"))
    case "restart":
      app.terminate()
      app.launch()
    default:
      break
    }
  }

  private func collect(_ node: XCUIElementSnapshot, into seen: inout [Seen]) {
    let value = node.value.map { "\($0)" } ?? ""
    if !node.label.isEmpty || !value.isEmpty || node.elementType == .keyboard {
      let box = node.frame
      seen.append(
        Seen(
          kind: node.elementType.rawValue, label: node.label, value: value, hint: node.placeholderValue ?? "",
          frame: [box.minX, box.minY, box.width, box.height].map { $0.isFinite ? $0 : -1 }, focused: node.hasFocus,
          enabled: node.isEnabled))
    }
    node.children.forEach { collect($0, into: &seen) }
  }
}
