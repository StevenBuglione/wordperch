import XCTest

/// Walks the real app against a running server: connect, sign in, home, library, book, reader and
/// settings. Run with a development stack (tools/dev/stack.py) reachable at WP_SERVER:
///
///   TEST_RUNNER_WP_SERVER=http://127.0.0.1:18791 TEST_RUNNER_WP_KEY=… xcodebuild test …
///
/// Each step keeps a screenshot in the test result.
final class ReaderFlowTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
    }

    func testReaderFlow() throws {
        let env = ProcessInfo.processInfo.environment
        guard let server = env["WP_SERVER"], let key = env["WP_KEY"] else {
            throw XCTSkip("Set TEST_RUNNER_WP_SERVER and TEST_RUNNER_WP_KEY to run against a server.")
        }
        app.launch()

        let address = field()
        XCTAssertTrue(address.waitForExistence(timeout: 20), "the connect screen shows an address field")
        keep("1-connect")
        type(server, into: address)
        // The keyboard's return key is also labelled Continue; either one goes on.
        app.buttons.matching(NSPredicate(format: "label ==[c] 'Continue'")).firstMatch.tap()

        XCTAssertTrue(text(containing: "Sign in to your library").waitForExistence(timeout: 20), "the sign-in screen opens")
        keep("2-sign-in")
        // The stack's reader signs in with a disposable API key rather than a password.
        button("Use an API key instead").tap()
        XCTAssertTrue(text(containing: "API key").waitForExistence(timeout: 10), "the key field shows")
        let secret = field()
        type(key, into: secret)
        button("Sign in").tap()

        XCTAssertTrue(matching("label BEGINSWITH 'Continue' OR label BEGINSWITH 'Start' OR label BEGINSWITH 'Resume'").waitForExistence(timeout: 20),
                      "the home offers the current book")
        // First launch: Welcome asks three things, then Home.
        if text(containing: "Welcome").waitForExistence(timeout: 3) {
            keep("3-welcome")
            button("Start reading").tap()
        }
        sleep(2)
        keep("3-home")

        button("Library").tap()
        XCTAssertTrue(text(containing: "Not started").waitForExistence(timeout: 10), "the library opens")
        // The order follows when books were added, so the book may be further down.
        for _ in 0..<5 where !(element("A Map of Quiet Rooms").exists && element("A Map of Quiet Rooms").isHittable) { app.swipeUp() }
        XCTAssertTrue(element("A Map of Quiet Rooms").waitForExistence(timeout: 10), "the library lists the books")
        keep("4-library")

        element("A Map of Quiet Rooms").tap()
        // The compact book page shortens "Start reading" to "Start".
        let read = matching("label == 'Start' OR label BEGINSWITH 'Start reading' OR label BEGINSWITH 'Resume' OR label BEGINSWITH 'Continue reading'")
        XCTAssertTrue(read.waitForExistence(timeout: 10), "the book opens")
        sleep(1)
        keep("5-book")

        read.tap()
        XCTAssertTrue(text(containing: "Chapter").waitForExistence(timeout: 20), "the reader shows the text")
        sleep(2)
        keep("6-reader")

        back().tap()
        XCTAssertTrue(read.waitForExistence(timeout: 10), "back on the book")
        back().tap()
        // The account button that opens settings sits on Home.
        button("Home").tap()
        // Its label is "Settings, " and the reader's initial.
        matching("label == 'Settings' OR label BEGINSWITH 'Settings,'").tap()
        XCTAssertTrue(element("Devices").waitForExistence(timeout: 10), "settings open")
        keep("7-settings")

        // Alerts while WordPerch is closed: route the admin's replies to phones, turn on this phone's alerts, allow
        // them, and take quiet hours away.
        element("Notifications").tap()
        XCTAssertTrue(text(containing: "What reaches you").waitForExistence(timeout: 10), "notifications open")
        text(containing: "Replies from your admin").tap()
        choose("Phones only")
        XCTAssertTrue(element("Phones only").waitForExistence(timeout: 5), "the route shows on its row")
        text(containing: "Quiet hours").tap()
        choose("Off")
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        app.swipeUp()
        // Compose can still be scrolling when XCTest considers the app idle. A tap
        // during deceleration stops the scroll and never reaches the switch.
        let alerts = app.switches["Alerts on this phone"]
        XCTAssertTrue(alerts.waitForExistence(timeout: 5))
        for _ in 0..<10 {
            let position = alerts.frame
            Thread.sleep(forTimeInterval: 0.35)
            if alerts.isHittable && alerts.frame == position { break }
        }
        XCTAssertTrue(alerts.isHittable)
        alerts.tap()
        let allow = springboard.buttons["Allow"]
        if allow.waitForExistence(timeout: 5) { allow.tap() }
        XCTAssertTrue(text(containing: "checks for news when the system lets it").waitForExistence(timeout: 15),
                      "without the relay, the device checks in the background")
        keep("8-alerts")
        // Leave WordPerch running in the background: news now has to reach it as an alert.
        XCUIDevice.shared.press(.home)
    }

    #if targetEnvironment(simulator)
    /// Only the isolated study fixture supplies this port. No private account or provider sign-in.
    func testSavedStudy() throws {
        let env = ProcessInfo.processInfo.environment
        guard let value = env["WP_STUDY_PORT"], let port = UInt16(value), port > 1023,
              let question = env["WP_STUDY_QUESTION"], let prompt = env["WP_STUDY_PROMPT"], !prompt.isEmpty else {
            throw XCTSkip("Run tests/integration/apple_study.py on a disposable simulator.")
        }
        func wait(_ item: XCUIElement, _ label: String, timeout: TimeInterval = 12) {
            guard item.waitForExistence(timeout: timeout) else {
                keep("missing-" + label)
                XCTFail("Missing \(label)")
                return
            }
        }
        func tap(_ label: String) {
            let item = text(containing: label)
            wait(item, label)
            item.tap()
        }
        try openStudy(port)
        wait(text(containing: "Resume quiz"), "resume")
        // Compose can publish semantics before the first painted Home frame.
        Thread.sleep(forTimeInterval: 0.9)
        for label in ["Resume quiz", "Saved explanation", "Saved recap"] {
            XCTAssertTrue(text(containing: label).isHittable, "Reach \(label) without a horizontal swipe")
        }
        keep("home")
        tap("Resume quiz")
        wait(text(containing: question), "question")
        // The pending question is whatever kind the synthetic quiz has there: a self-check or a pick (#112).
        wait(text(containing: prompt), "prompt")
        keep("quiz")
        button("Close").tap()
        wait(text(containing: "Resume quiz"), "return")
        tap("Saved explanation")
        wait(text(containing: "Mara left the iron key with Jory."), "explanation")
        wait(text(containing: "#explanation"), "explanation-tag")
        wait(text(containing: "Read passage"), "read")
        keep("saved-explanation")
        tap("Saved recap")
        wait(text(containing: "Jory promised to keep the lantern lit until morning."), "recap")
        wait(text(containing: "#recap"), "recap-tag")
        wait(text(containing: "Saved explanation"), "linked-explanation")
        keep("linked-recap")
        tap("Saved explanation")
        wait(text(containing: "Saved recap"), "linked-recap")
        tap("Read passage")
        // The first chapter has to open the EPUB and publish the reader's text to XCTest.
        wait(app.staticTexts["At dusk the wind swung around and the rain stopped."], "reader", timeout: 30)
        wait(text(containing: "Mara left the old iron key with Jory by the river."), "passage")
        // Keep the last paragraphs visible past both scroll settling and autosave.
        Thread.sleep(forTimeInterval: 3)
        keep("cited-passage")
        back().tap()
        wait(text(containing: "Read passage"), "returned-note")
        wait(text(containing: "Mara left the iron key with Jory."), "returned-explanation")
        wait(text(containing: "#explanation"), "returned-explanation-tag")
        keep("returned-note")
        tap("Explain")
        wait(text(containing: "Sources only"), "source")
        tap("Sources only")
        wait(text(containing: "Back to explanation"), "settings")
        // One list of AI accounts since #27 (4dd09683); the device-only "Personal accounts" group is gone.
        wait(text(containing: "Your AI accounts"), "providers")
        wait(text(containing: "Keep this book private"), "book-policy")
        keep("models-and-privacy")
        tap("Keep this book private")
        wait(text(containing: "Only sources and models on this server"), "book-private")
        tap("Keep this book private")
        wait(text(containing: "Use usual settings"), "privacy-confirm")
        keep("privacy-confirm")
        tap("Cancel")
        tap("Keep this book private")
        tap("Use usual settings")
        wait(text(containing: "Turn on to block personal AI"), "book-restored")
        tap("Back to explanation")
        wait(text(containing: "Sources only"), "returned-source")
        wait(text(containing: "Mara left the old iron key with Jory by the river."), "original-source")
        keep("returned-source")
        let people = element("People")
        if !people.isHittable {
            // The note detail is on the right in a split view.
            let start = app.coordinate(withNormalizedOffset: CGVector(dx: 0.72, dy: 0.77))
            start.press(forDuration: 0.1, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.72, dy: 0.33)))
        }
        wait(people, "people")
        people.tap()
        let jory = element("Jory")
        wait(jory, "name")
        jory.tap()
        let cited = element("Read passage")
        wait(cited, "people-citation")
        Thread.sleep(forTimeInterval: 0.7)
        XCTAssertTrue(cited.isHittable)
        keep("people")
        cited.tap()
        wait(app.staticTexts["At dusk the wind swung around and the rain stopped."], "people-reader", timeout: 30)
        back().tap()
        wait(jory, "returned-person")
        wait(cited, "returned-citation")
        Thread.sleep(forTimeInterval: 0.7)
        XCTAssertTrue(cited.isHittable)
        keep("people-return")
        app.terminate()
        app.launch()
        tap("Resume quiz")
        wait(text(containing: question), "resumed-question")
        wait(text(containing: prompt), "resumed-prompt")
        keep("resumed-quiz")
    }

    /// Turning the iPhone sideways turns WordPerch with it, and the reader's Orientation setting can hold it upright.
    /// The chat puts the keyboard away as Messages does (#211): a drag through the conversation, a tap outside the
    /// composer and Send each hide it, so the answer has the screen.
    func testChatKeyboard() throws {
        let env = ProcessInfo.processInfo.environment
        guard let value = env["WP_STUDY_PORT"], let port = UInt16(value), port > 1023 else {
            throw XCTSkip("Run tests/integration/apple_study.py on a disposable simulator.")
        }
        try openStudy(port)
        need(button("Chats"), "chats-tab", timeout: 20)
        button("Chats").tap()
        need(button("New chat"), "new-chat")
        button("New chat").tap()
        let composer = field()
        need(composer, "composer")
        let keyboard = app.keyboards.firstMatch
        func hidden(_ step: String) {
            XCTAssertTrue(keyboard.waitForNonExistence(timeout: 4), "\(step) puts the keyboard away")
            keep("keyboard-after-" + step)
        }
        type("Why does Mara keep the key?", into: composer)
        keep("keyboard-up")
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.3))
            .press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.6)))
        hidden("drag")
        type("", into: composer)
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.25)).tap()
        hidden("tap")
        type("", into: composer)
        button("Send").tap()
        hidden("send")
    }

    func testTurnsSideways() throws {
        guard let value = ProcessInfo.processInfo.environment["WP_STUDY_PORT"], let port = UInt16(value), port > 1023 else {
            throw XCTSkip("Run tests/integration/apple_study.py --test testTurnsSideways on a disposable simulator.")
        }
        guard UIDevice.current.userInterfaceIdiom == .phone else { throw XCTSkip("iPad already turns every way.") }
        try openStudy(port)
        let home = text(containing: "Resume quiz")
        need(home, "home")
        for (side, name) in [(UIDeviceOrientation.landscapeLeft, "left"), (.landscapeRight, "right")] {
            turn(side)
            XCTAssertTrue(lies(wide: true), "Home turns \(name)")
            XCTAssertTrue(home.isHittable, "Home stays usable turned \(name)")
            keep("home-landscape-" + name, screen: true)
        }
        turn(.portrait)
        XCTAssertTrue(lies(wide: false), "Home turns back upright")

        text(containing: "Saved explanation").tap()
        need(text(containing: "Read passage"), "read")
        text(containing: "Read passage").tap()
        let passage = app.staticTexts["At dusk the wind swung around and the rain stopped."]
        need(passage, "reader", timeout: 30)
        turn(.landscapeLeft)
        XCTAssertTrue(lies(wide: true), "The reader turns with Auto-rotate, the default")
        Thread.sleep(forTimeInterval: 1)
        keep("reader-landscape", screen: true)

        // Hold it upright from the reader's Display settings while the iPhone stays sideways.
        let display = element("Display")
        if !display.waitForExistence(timeout: 3) || !display.isHittable {
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
        }
        need(display, "display")
        display.tap()
        reach("Portrait")
        keep("reader-display-landscape", screen: true)
        element("Portrait").tap()
        XCTAssertTrue(lies(wide: false), "Portrait holds the reader upright even with the iPhone sideways")
        keep("reader-held-upright")
        reach("Auto-rotate")
        element("Auto-rotate").tap()
        XCTAssertTrue(lies(wide: true), "Auto-rotate lets it turn again")
        reach("Portrait")
        element("Portrait").tap()
        XCTAssertTrue(lies(wide: false), "held upright again")

        // Leaving the reader lets the rest of WordPerch turn.
        element("Close Display").tap()
        Thread.sleep(forTimeInterval: 0.8)
        if !(back().exists && back().isHittable) {
            // The reader's tools hide while reading; a tap in the page brings them back.
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
        }
        need(back(), "back")
        back().tap()
        XCTAssertTrue(passage.waitForNonExistence(timeout: 10), "the reader closes")
        XCTAssertTrue(lies(wide: true), "Outside the reader the iPhone turns sideways again")
        keep("left-reader-landscape", screen: true)
        turn(.portrait)
    }

    /// Focus on an iPhone held upright pins the focus letter about 38% across, keeps long words whole on one line at
    /// 70% of the base size or more, and splits only a word that can't fit even then (#181).
    func testFocusLongWords() throws {
        guard let value = ProcessInfo.processInfo.environment["WP_STUDY_PORT"], let port = UInt16(value), port > 1023 else {
            throw XCTSkip("Run tests/integration/apple_study.py --test testFocusLongWords on a disposable simulator.")
        }
        guard UIDevice.current.userInterfaceIdiom == .phone else { throw XCTSkip("Only a phone held upright moves the word.") }
        try openStudy(port, way: "Focus")
        button("Library").tap()
        let book = element("The Lantern")
        need(book, "library", timeout: 15)
        book.tap()
        let read = matching("label == 'Start' OR label BEGINSWITH 'Start reading' OR label BEGINSWITH 'Resume' OR label BEGINSWITH 'Continue reading'")
        need(read, "book")
        read.tap()
        let width = app.windows.firstMatch.frame.width
        // Focus's base size on an upright phone is 48 points.
        let base: CGFloat = 48
        for (index, shown) in ["Notwithstanding", "Responsibilities", "Antidisestabli-"].enumerated() {
            if index > 0 { button("Ahead a sentence").tap() }
            let word = element(shown)
            need(word, "word-" + shown, timeout: 20)
            Thread.sleep(forTimeInterval: 0.8)
            let frame = word.frame
            keep("focus-" + shown.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "-")))
            XCTAssertGreaterThanOrEqual(frame.minX, 0, "\(shown) starts on screen: \(frame)")
            XCTAssertLessThanOrEqual(frame.maxX, width, "\(shown) ends on screen: \(frame)")
            XCTAssertGreaterThanOrEqual(frame.height, base * 0.7, "\(shown) keeps at least 70% of the base size: \(frame)")
            XCTAssertLessThan(frame.height, base * 1.9, "\(shown) stays on one line: \(frame)")
        }
    }
    #endif

    /// Connects to the isolated study fixture, signs in with its synthetic key and goes past Welcome to Home.
    private func openStudy(_ port: UInt16, way: String = "Page") throws {
        app.launch()
        let address = field()
        need(address, "server")
        let origin = "http://127.0.0.1:\(port)"
        type(origin, into: address)
        // A cold simulator can still be finishing its keyboard transition after
        // typeText returns. Wait for Compose to publish the full address first.
        let entered = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", origin), object: address)
        XCTAssertEqual(XCTWaiter.wait(for: [entered], timeout: 6), .completed)
        // Fresh iPhones may put the QuickPath lesson over the keyboard. Its first
        // outside tap is consumed, and it has a second button named Continue.
        let lesson = text(containing: "Speed up your typing by sliding your finger")
        if lesson.waitForExistence(timeout: 4) {
            let bottom = lesson.frame.maxY
            let actions = app.buttons.matching(NSPredicate(format: "label == 'Continue'"))
            let dismiss = try XCTUnwrap(actions.allElementsBoundByIndex.first { $0.frame.midY > bottom })
            dismiss.tap()
            XCTAssertTrue(lesson.waitForNonExistence(timeout: 6))
        }
        element("Continue").tap()
        let useKey = text(containing: "Use an API key instead")
        need(useKey, "use-key")
        useKey.tap()
        need(field(), "key")
        type("synthetic-reader", into: field())
        element("Sign in").tap()
        need(text(containing: "Welcome"), "welcome")
        button(way).tap()
        button("Start reading").tap()
    }

    private func need(_ item: XCUIElement, _ label: String, timeout: TimeInterval = 12) {
        guard item.waitForExistence(timeout: timeout) else {
            keep("missing-" + label)
            XCTFail("Missing \(label)")
            return
        }
    }

    /// Turned sideways the Display panel docks on the right and Orientation sits at its end: scroll the panel to it.
    private func reach(_ label: String) {
        let choice = element(label)
        for _ in 0..<6 where !(choice.exists && choice.isHittable) {
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.8))
                .press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.25)))
            Thread.sleep(forTimeInterval: 0.6)
        }
        need(choice, label)
    }

    private func turn(_ side: UIDeviceOrientation) {
        XCUIDevice.shared.orientation = side
        Thread.sleep(forTimeInterval: 1.5)
    }

    /// Whether WordPerch's window lies wide (sideways) or tall, waiting up to five seconds for a turn to finish.
    private func lies(wide: Bool) -> Bool {
        let window = app.windows.firstMatch
        for _ in 0..<10 {
            let frame = window.frame
            if (frame.width > frame.height) == wide { return true }
            Thread.sleep(forTimeInterval: 0.5)
        }
        return false
    }

    /// Compose text fields appear as text views (secure ones as secure text fields) to XCUITest.
    private func field() -> XCUIElement {
        let kinds: [XCUIElement.ElementType] = [.textView, .textField, .secureTextField]
        let any = app.descendants(matching: .any).matching(NSPredicate(format: "elementType IN %@", kinds.map { $0.rawValue }))
        return any.firstMatch
    }

    /// Taps the field until the keyboard is up, then types: a tap during the screen's entrance can land before it takes focus.
    private func type(_ text: String, into field: XCUIElement) {
        for _ in 0..<5 {
            field.tap()
            if app.keyboards.firstMatch.waitForExistence(timeout: 3) { break }
            sleep(1)
        }
        field.typeText(text)
    }

    /** Picks [label] in the open choice sheet: the sheet comes last, after a row that may show the same words. */
    private func choose(_ label: String) {
        XCTAssertTrue(element(label).waitForExistence(timeout: 5), "the choice \(label) shows")
        app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", label)).allElementsBoundByIndex.last!.tap()
    }

    private func button(_ label: String) -> XCUIElement {
        let match = app.buttons[label]
        return match.waitForExistence(timeout: 5) ? match : element(label)
    }

    private func element(_ label: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", label)).firstMatch
    }

    private func matching(_ format: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: format)).firstMatch
    }

    /// The back control: "Back" on a phone, "Back to Library" where the page names where it returns.
    private func back() -> XCUIElement {
        matching("label == 'Back' OR label BEGINSWITH 'Back to'")
    }

    private func text(containing part: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", part)).firstMatch
    }

    /// The whole screen as the reader sees it; `screen` captures it from the display, the right way up when turned sideways.
    private func keep(_ name: String, screen: Bool = false) {
        let shot = XCTAttachment(screenshot: screen ? XCUIScreen.main.screenshot() : app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }
}
