import XCTest

final class AllowAlerts: XCTestCase {
  func testAllow() {
    let question = XCUIApplication(bundleIdentifier: "com.apple.springboard").alerts.firstMatch
    XCTAssertTrue(question.waitForExistence(timeout: 180), "iOS never asked about notifications")
    question.buttons["Allow"].tap()
    XCTAssertTrue(question.waitForNonExistence(timeout: 30), "the question stayed")
  }
}
