import XCTest

final class GatewayUITests: XCTestCase {
    func testAppsShareOneLauncherAndTallyPersists() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        app.buttons.containing(.staticText, identifier:"Tally").firstMatch.tap()
        let plus = app.buttons["Add one"]
        XCTAssertTrue(plus.waitForExistence(timeout:8))
        plus.tap()
        let value = app.staticTexts["Tally count"].value as? String
        XCTAssertNotNil(value)
        app.navigationBars.buttons.element(boundBy:0).tap()
        app.buttons.containing(.staticText, identifier:"Wordperch").firstMatch.tap()
        XCTAssertTrue(app.webViews.firstMatch.waitForExistence(timeout:20))
        XCTAssertTrue(app.webViews.staticTexts.firstMatch.waitForExistence(timeout:30))
        app.navigationBars.buttons.element(boundBy:0).tap()
        app.buttons.containing(.staticText, identifier:"Tally").firstMatch.tap()
        XCTAssertEqual(app.staticTexts["Tally count"].value as? String,value)
        app.buttons["Subtract one"].tap()
    }

    // Run against the paired Even simulator when explicitly requested by the developer.
    func testCompanionCanOpenAndControlAnApp() throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["PERCH_GATEWAY_LIVE_TEST"] == "1")
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-PerchLocalTestServer"]
        app.launch()
        app.buttons["Start companion session"].tap()
        XCTAssertTrue(app.staticTexts["Glasses accepted a display update"].waitForExistence(timeout:30))
        // The external glasses simulator runner swipes down and taps to open Tally.
        let count = app.staticTexts["Tally count"]
        XCTAssertTrue(count.waitForExistence(timeout:35))
        let first = try XCTUnwrap(Int(count.value as? String ?? ""))
        let incremented = app.staticTexts.matching(NSPredicate(format:"label == %@ AND value == %@", "Tally count", String(first + 1))).firstMatch
        XCTAssertTrue(incremented.waitForExistence(timeout:25))
        app.buttons["Subtract one"].tap()
        app.navigationBars.buttons.element(boundBy:0).tap()
        app.buttons["End companion session"].tap()
    }
}
