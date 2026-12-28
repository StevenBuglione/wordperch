import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  private var alerts: AlertBridge?
  private let inbox = InboxRefresh()

  override func responds(to selector: Selector!) -> Bool {
    if selector == #selector(UIApplicationDelegate.application(_:didReceiveRemoteNotification:fetchCompletionHandler:)) ||
       selector == #selector(UIApplicationDelegate.application(_:performFetchWithCompletionHandler:)) {
      return true
    }
    return super.responds(to: selector)
  }

  override func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
    alerts?.token(token)
    super.application(application, didRegisterForRemoteNotificationsWithDeviceToken: token)
  }

  override func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
    alerts?.token(nil)
    super.application(application, didFailToRegisterForRemoteNotificationsWithError: error)
  }

  override func application(_ application: UIApplication, performFetchWithCompletionHandler done: @escaping (UIBackgroundFetchResult) -> Void) {
    inbox.check { done($0 ? .newData : .failed) }
  }

  override func application(_ application: UIApplication, didReceiveRemoteNotification info: [AnyHashable: Any],
                            fetchCompletionHandler done: @escaping (UIBackgroundFetchResult) -> Void) {
    inbox.check { done($0 ? .newData : .failed) }
  }

  override func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
                            completionHandler: @escaping () -> Void) {
    if !SoundFetch.shared.handle(identifier, completionHandler) {
      super.application(application, handleEventsForBackgroundURLSession: identifier,
                        completionHandler: completionHandler)
    }
  }

  private var biometrics: BiometricsBridge?
  private var sounds: SoundBridge?
  private var diagnostics: DiagnosticsBridge?
  private var lock: LockBridge?
  private var network: NetworkBridge?
  private var screen: ScreenBridge?
  private var voice: VoiceBridge?
  private var speech: SpeechBridge?
  private var audio: AudioBridge?
  private var playback: PlaybackBridge?
  private var music: MusicBridge?
  private var shelf: LibraryShelf?
  private var scanner: CodeScanner?

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    NotificationCenter.default.addObserver(self, selector: #selector(restoreReaderWindow(_:)),
        name: UIScene.willConnectNotification, object: nil)
    inbox.register()
    SoundFetch.shared.wake()
    NotificationCenter.default.addObserver(forName: UIApplication.didEnterBackgroundNotification,
        object: nil, queue: .main) { _ in InboxRefresh.schedule() }
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  @objc private func restoreReaderWindow(_ notification: Notification) {
    guard let scene = notification.object as? UIWindowScene,
          scene.session.role == .windowApplication,
          !(scene.delegate is FlutterSceneDelegate),
          scene.windows.isEmpty else { return }

    let delegate = SceneDelegate()
    scene.delegate = delegate
    let window = UIWindow(windowScene: scene)
    delegate.window = window
    window.rootViewController = UIStoryboard(name: "Main", bundle: nil).instantiateInitialViewController()
    window.makeKeyAndVisible()
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    alerts = AlertBridge(engineBridge.applicationRegistrar.messenger())
    biometrics = BiometricsBridge(engineBridge.applicationRegistrar.messenger())
    diagnostics = DiagnosticsBridge(engineBridge.applicationRegistrar.messenger())
    lock = LockBridge(engineBridge.applicationRegistrar.messenger())
    network = NetworkBridge(engineBridge.applicationRegistrar.messenger())
    sounds = SoundBridge(engineBridge.applicationRegistrar.messenger())
    screen = ScreenBridge(engineBridge.applicationRegistrar.messenger())
    voice = VoiceBridge(engineBridge.applicationRegistrar.messenger())
    speech = SpeechBridge(engineBridge.applicationRegistrar.messenger())
    audio = AudioBridge(engineBridge.applicationRegistrar.messenger())
    playback = PlaybackBridge(engineBridge.applicationRegistrar.messenger())
    music = MusicBridge(engineBridge.applicationRegistrar.messenger())
    shelf = LibraryShelf(engineBridge.applicationRegistrar.messenger())
    scanner = CodeScanner(engineBridge.applicationRegistrar)
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    let channel = FlutterMethodChannel(
      name: "wordperch/installation",
      binaryMessenger: engineBridge.applicationRegistrar.messenger()
    )
    channel.setMethodCallHandler { call, result in
      let defaults = UserDefaults.standard
      let server = defaults.string(forKey: "wordperch.server")
      let cookies = defaults.string(forKey: "wordperch.session.cookies")
      func displayKey(_ key: String) -> Bool {
        key.range(of: "^(adding[.]shown[.]https?://.{1,1024}[.]reader[.].{1,512}|alerts[.](device|language|reader|seen|readDay|remindedDay|book|pref[.]notify[.](newBooks|xray|admin|helpers|quiet|whileReading|reminder))|push[.](state|device|registered)|ui[.]language|films[.]aside|menu[.]beside|signIn[.]openings|welcomed|ai[.]seen|live[.]met|serverName|search[.](recent|found)|chat[.](drafts|place|unread)([.]https?://.{1,1024}[.](reader|display)[.].{1,512})?|notebook[.](hint|unsent|page|steps)[.]https?://.{1,1024}[.](reader|display)[.].{1,512}|notebook[.]pins[.]https?://.{1,1024}[.](reader|display)[.].{1,512}|mode|ask[.]pane|ask[.]pins[.]https?://.{1,1024}[.]reader[.].{1,512}[.].{1,512}|home[.](rows|shape)|appearance[.]v1|fonts[.]kept[.][a-zA-Z0-9_-]{1,186}|saved[.](books|recordings|placesListed|reader|dropped)|a11y[.](motion|solid|bold|detail|ring|follow)|notes[.]waiting|notes[.]lastReader|((cards|notes)[.]waiting|notes[.](drafts|words))[.]https?://.{1,1024}[.](reader|display)[.].{1,512}|places[.]left[.]((heard|finished)[.])?https?://.{1,1024}[.]reader[.].{1,512}|reader[.]way|reader[.]focusVoice|reader[.]holdHints|reader[.]tvMenu|reader[.]focusStyle[.][0-9a-f]{64}|reader[.]wpm|reader[.](mode|offered)[.].{1,512}[.].{1,512}|listen[.](voice|rate|recordedRate)|speech[.]online[.](voice|dictation)[.].{1,512}|music[.]volume|reader[.]themes|reader[.](theme|shade|bold|textScale|font|spacing|paragraphs|indent|hyphens|letters|words|margins|layout|turn|pages|columns|justify|dropCaps|focusWpm|focusTop|focusWords|focusPause|focusFont|focusTried)(@.{1,512})?|reader[.]translateTo|reader[.]pdfView[.].{1,512}|comic[.](direction|layout)@(book|series):.{1,512})$", options: .regularExpression) != nil
      }
      switch call.method {
      case "leaveOutOfBackup":
        guard let path = call.arguments as? String else {
          result(FlutterError(code: "invalid_folder", message: nil, details: nil))
          return
        }
        var folder = URL(fileURLWithPath: path, isDirectory: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? folder.setResourceValues(values)
        result(nil)
      case "shareText":
        guard let text = call.arguments as? String,
              let scene = UIApplication.shared.connectedScenes
                .compactMap({ $0 as? UIWindowScene })
                .first(where: { $0.activationState == .foregroundActive }),
              var top = scene.windows.first(where: { $0.isKeyWindow })?.rootViewController
        else {
          result(false)
          return
        }
        while let presented = top.presentedViewController { top = presented }
        let sheet = UIActivityViewController(activityItems: [text], applicationActivities: nil)
        sheet.popoverPresentationController?.sourceView = top.view
        sheet.popoverPresentationController?.sourceRect = CGRect(
          x: top.view.bounds.midX, y: top.view.bounds.midY, width: 1, height: 1)
        top.present(sheet, animated: true)
        result(true)
      case "readDisplay":
        guard let keys = call.arguments as? [String], keys.allSatisfy(displayKey) else {
          result(FlutterError(code: "invalid_key", message: nil, details: nil))
          return
        }
        var values: [String: String] = [:]
        for key in keys { values[key] = defaults.string(forKey: "wordperch." + key) }
        result(values)
      case "writeDisplay":
        guard let changes = call.arguments as? [String: Any], changes.keys.allSatisfy(displayKey) else {
          result(FlutterError(code: "invalid_key", message: nil, details: nil))
          return
        }
        for (key, value) in changes { defaults.set(value as? String, forKey: "wordperch." + key) }
        if let reader = changes["notes.lastReader"] { SoundFetch.shared.reader(reader as? String) }
        result(nil)
      case "namespace":
        let key = "wordperch.keychain.namespace"
        let namespace = defaults.string(forKey: key) ?? UUID().uuidString
        defaults.set(namespace, forKey: key)
        result(namespace)
      case "installation":
        result(["server": server as Any, "cookies": cookies as Any, "tv": false,
                "transferred": defaults.bool(forKey: "wordperch.transferred")])
      case "finishImport":
        guard let snapshot = call.arguments as? [String: Any],
              server == (snapshot["server"] as? String),
              cookies == (snapshot["cookies"] as? String) else {
          result(false)
          return
        }
        defaults.set("[]", forKey: "wordperch.session.cookies")
        defaults.set(true, forKey: "wordperch.transferred")
        result(true)
      default:
        result(FlutterMethodNotImplemented)
      }
    }
  }
}
