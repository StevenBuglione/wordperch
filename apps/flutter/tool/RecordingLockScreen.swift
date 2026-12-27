import XCTest

private struct State: Decodable {
  let playing: Bool
  let chapter: Int?
  let seconds: Double
  let under: Double
  let error: String?
}

final class RunnerTests: XCTestCase {
  private let desk = URL(fileURLWithPath: "WORDPERCH_DESK")
  private let ahead = "(skip )?.{0,8}(forward|ahead).{0,16}"
  private let back = "(skip )?.{0,8}(back|rewind).{0,16}"
  private let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")

  private func state() throws -> State {
    let failed = desk.appendingPathComponent("failed")
    if let trouble = try? String(contentsOf: failed, encoding: .utf8) { XCTFail(trouble) }
    return try JSONDecoder().decode(State.self, from: Data(contentsOf: desk.appendingPathComponent("state.json")))
  }

  private func wait(_ seconds: Double) {
    RunLoop.current.run(until: Date(timeIntervalSinceNow: seconds))
  }

  private func picture(_ name: String) throws {
    try XCUIScreen.main.screenshot().pngRepresentation.write(to: desk.appendingPathComponent("\(name).png"))
    try springboard.debugDescription.write(
      to: desk.appendingPathComponent("\(name).txt"), atomically: true, encoding: .utf8)
  }

  private func button(_ words: String) -> XCUIElement {
    springboard.descendants(matching: .any)
      .matching(NSPredicate(format: "label MATCHES[c] %@ AND isEnabled == true", words)).firstMatch
  }

  private func controlCentre() {
    let top = springboard.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.01))
    top.press(forDuration: 0.1, thenDragTo: springboard.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.6)))
    wait(2)
  }

  private func findControls() throws {
    for turn in 1...4 {
      if button(ahead).waitForExistence(timeout: 6) { return try placed("lock screen", turn) }
      lock()
      lock()
    }
    try picture("without")
    controlCentre()
    try picture("centre")
    if button(ahead).waitForExistence(timeout: 6) { return try placed("Control Centre", 1) }
    try placed("neither", 0)
    XCTFail("the system shows no controls, on the lock screen or in Control Centre")
  }

  private func placed(_ place: String, _ turn: Int) throws {
    try "\(place), turn \(turn)".write(
      to: desk.appendingPathComponent("controls.txt"), atomically: true, encoding: .utf8)
  }

  private func press(_ words: String) {
    let found = button(words)
    XCTAssertTrue(found.waitForExistence(timeout: 8), "no button for \(words)")
    found.tap()
    wait(1.5)
  }

  private func lock() {
    XCUIDevice.shared.perform(NSSelectorFromString("pressLockButton"))
    wait(2)
  }

  func testLockScreen() throws {
    continueAfterFailure = false
    let app = XCUIApplication()
    app.launch()
    let end = Date(timeIntervalSinceNow: 60)
    while (try? state())?.seconds ?? 0 < 3 {
      XCTAssertLessThan(Date(), end, "the recording never started")
      wait(0.5)
    }
    lock()
    let before = try state()
    wait(6)
    let later = try state()
    XCTAssertGreaterThan(later.seconds - before.seconds, 4, "the recording stops with the screen")
    XCTAssertGreaterThan(later.under - before.under, 4, "the music stops with the screen")
    lock()
    try findControls()
    try picture("locked")
    var from = try state()
    press(ahead)
    XCTAssertGreaterThan(try state().seconds - from.seconds, 28, "30 seconds ahead")
    from = try state()
    press(back)
    XCTAssertLessThan(try state().seconds - from.seconds, -8, "15 seconds back")
    press("pause")
    XCTAssertFalse(try state().playing, "pause")
    from = try state()
    wait(1.5)
    XCTAssertEqual(try state().seconds, from.seconds, accuracy: 0.2, "a paused place")
    try picture("paused")
    press("play")
    XCTAssertTrue(try state().playing, "play")
    for _ in 1...9 where try state().chapter == 0 { press(ahead) }
    wait(2)
    XCTAssertEqual(try state().chapter, 1, "the next file")
    XCTAssertTrue(springboard.staticTexts["The Crossing"].waitForExistence(timeout: 8), "the new chapter")
    try picture("crossing")
  }
}
