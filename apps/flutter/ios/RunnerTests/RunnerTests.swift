import XCTest

final class RunnerTests: XCTestCase {
  func testUpdateIdentity() {
    let bundle = Bundle.main
    XCTAssertEqual(bundle.bundleIdentifier, "com.wordperch.app")
    XCTAssertEqual(bundle.object(forInfoDictionaryKey: "CFBundleDisplayName") as? String, "WordPerch")
    let build = bundle.object(forInfoDictionaryKey: "CFBundleVersion") as? String
    XCTAssertGreaterThan(Int(build ?? "") ?? 0, 0)
  }
}
