package wordperch.ui.screens

import androidx.compose.ui.window.ComposeUIViewController
import kotlinx.cinterop.BetaInteropApi
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.coroutines.MainScope
import platform.Foundation.NSApplicationSupportDirectory
import platform.Foundation.NSFileManager
import platform.Foundation.NSSearchPathForDirectoriesInDomains
import platform.Foundation.NSString
import platform.Foundation.NSTimeZone
import platform.Foundation.NSUTF8StringEncoding
import platform.Foundation.NSUserDomainMask
import platform.Foundation.create
import platform.Foundation.localTimeZone
import platform.Foundation.secondsFromGMT
import platform.Foundation.stringWithContentsOfFile
import platform.Foundation.writeToFile
import platform.UserNotifications.UNAuthorizationOptionAlert
import platform.UserNotifications.UNAuthorizationOptionSound
import platform.UserNotifications.UNMutableNotificationContent
import platform.UserNotifications.UNNotification
import platform.UserNotifications.UNNotificationPresentationOptionBanner
import platform.UserNotifications.UNNotificationPresentationOptionList
import platform.UserNotifications.UNNotificationPresentationOptions
import platform.UserNotifications.UNNotificationRequest
import platform.UserNotifications.UNUserNotificationCenter
import platform.UserNotifications.UNUserNotificationCenterDelegateProtocol
import platform.darwin.NSObject
import kotlin.coroutines.resume
import kotlin.coroutines.suspendCoroutine
import platform.Foundation.NSURL
import platform.Foundation.NSUserDefaults
import platform.UIKit.UIApplication
import platform.UIKit.UIDevice
import platform.UIKit.UIUserInterfaceIdiomPad
import platform.UIKit.UIViewController
import platform.UIKit.popoverPresentationController
import wordperch.client.KeyValueStore
import wordperch.ui.tokens.Device

/** iPhone and iPad. The session lives in the app's own defaults, as on Android in its preferences. */
class IosPlatform : Platform {
    override fun voiceAudio() = IosVoiceAudio()
    override fun accounts(server: String, reader: String) = iosAccounts(server, reader)
    override val systemReduceMotion: Boolean get() = platform.UIKit.UIAccessibilityIsReduceMotionEnabled()
    override fun watchMotion(changed: () -> Unit): () -> Unit {
        val center = platform.Foundation.NSNotificationCenter.defaultCenter
        val token = center.addObserverForName(platform.UIKit.UIAccessibilityReduceMotionStatusDidChangeNotification,
            null, platform.Foundation.NSOperationQueue.mainQueue) { changed() }
        return { center.removeObserver(token) }
    }

    override val device: Device =
        if (UIDevice.currentDevice.userInterfaceIdiom == UIUserInterfaceIdiomPad) Device.TABLET else Device.PHONE

    override val store: KeyValueStore = object : KeyValueStore {
        private val defaults = NSUserDefaults.standardUserDefaults
        override fun get(key: String) = defaults.stringForKey("wordperch.$key")
        override fun put(key: String, value: String) = defaults.setObject(value, "wordperch.$key")
        override fun remove(key: String) = defaults.removeObjectForKey("wordperch.$key")
    }

    override val deviceName: String = UIDevice.currentDevice.name.take(64)
    override val timeZone: String get() = NSTimeZone.localTimeZone.name
    override fun font(id: String, data: ByteArray, weight: Int, italic: Boolean): androidx.compose.ui.text.font.Font =
        androidx.compose.ui.text.platform.Font(id, data, androidx.compose.ui.text.font.FontWeight(weight),
            if (italic) androidx.compose.ui.text.font.FontStyle.Italic else androidx.compose.ui.text.font.FontStyle.Normal)
    override val swipesBack: Boolean get() = true

    override val speaker: Speaker by lazy { IosSpeaker() }
    override val screenReaderOn: Boolean get() = platform.UIKit.UIAccessibilityIsVoiceOverRunning()
    // The screen's own brightness is kept and given back when the reader closes the book.
    private var deviceBrightness: Double? = null
    override val canLockPortrait: Boolean get() = device == Device.PHONE
    override fun lockPortrait(on: Boolean) = holdUpright(on)

    override val canSetBrightness: Boolean get() = true
    override fun screenBrightness(level: Float?) {
        val screen = platform.UIKit.UIScreen.mainScreen
        if (level == null) { deviceBrightness?.let { screen.brightness = it }; deviceBrightness = null; return }
        if (deviceBrightness == null) deviceBrightness = screen.brightness
        screen.brightness = level.coerceIn(0.05f, 1f).toDouble()
    }

    override fun share(text: String): Shared {
        val root = UIApplication.sharedApplication.keyWindow?.rootViewController ?: return Shared.NONE
        var top: UIViewController = root
        while (true) top = top.presentedViewController ?: break
        val sheet = platform.UIKit.UIActivityViewController(listOf(text), null)
        // On iPad the sheet is a popover and needs somewhere to point.
        sheet.popoverPresentationController?.sourceView = top.view
        top.presentViewController(sheet, animated = true, completion = null)
        return Shared.SHARED
    }

    // The idle timer dims and locks an iPhone or iPad; Focus and Listen hold it off while they play.
    override fun keepScreenOn(on: Boolean) {
        UIApplication.sharedApplication.idleTimerDisabled = on
    }

    override fun openUrl(url: String) {
        if (!url.startsWith("https://")) return
        val target = NSURL.URLWithString(url) ?: return
        UIApplication.sharedApplication.openURL(target, emptyMap<Any?, Any?>(), null)
    }

    // The provider's sign-in page in ASWebAuthenticationSession (#155). Nothing comes back through it: the reader copies
    // the provider's code and closes the page, so there is no callback scheme. It shares Safari's cookies, so a reader
    // already signed in at the provider isn't asked again.
    private var signIn: platform.AuthenticationServices.ASWebAuthenticationSession? = null
    private val signInAnchor = SignInAnchor()

    override fun openSignIn(url: String) {
        if (!url.startsWith("https://")) return
        val target = NSURL.URLWithString(url) ?: return
        signIn?.cancel()
        val session = platform.AuthenticationServices.ASWebAuthenticationSession(target, null) { _, _ -> signIn = null }
        session.presentationContextProvider = signInAnchor
        signIn = session
        if (!session.start()) { signIn = null; openUrl(url) }
    }

    // Saved books live in Application Support, one file each, written whole or not at all.
    @OptIn(ExperimentalForeignApi::class, BetaInteropApi::class)
    override val files: FileStore = object : FileStore {
        private val dir = (NSSearchPathForDirectoriesInDomains(NSApplicationSupportDirectory, NSUserDomainMask, true).firstOrNull() as? String)
            .orEmpty() + "/saved"
        init { NSFileManager.defaultManager.createDirectoryAtPath(dir, true, null, null) }
        override fun read(name: String): String? = NSString.stringWithContentsOfFile("$dir/$name", NSUTF8StringEncoding, null)
        override fun write(name: String, text: String): Boolean =
            NSString.create(string = text).writeToFile("$dir/$name", true, NSUTF8StringEncoding, null)
        override fun delete(name: String) { NSFileManager.defaultManager.removeItemAtPath("$dir/$name", null) }
    }

    override val canAlert: Boolean get() = true

    override suspend fun allowAlerts(): Boolean = suspendCoroutine { done ->
        UNUserNotificationCenter.currentNotificationCenter().requestAuthorizationWithOptions(UNAuthorizationOptionAlert or UNAuthorizationOptionSound) { ok, _ ->
            done.resume(ok)
        }
    }

    override fun alert(id: String, title: String, body: String) {
        val center = UNUserNotificationCenter.currentNotificationCenter()
        center.delegate = showWhileOpen
        val content = UNMutableNotificationContent().apply { setTitle(title); setBody(body) }
        center.addNotificationRequest(UNNotificationRequest.requestWithIdentifier(id, content, null), null)
    }

    override fun utcOffsetMinutes(): Int = (NSTimeZone.localTimeZone.secondsFromGMT / 60).toInt()

    // Woken through the owner's relay where it's on; otherwise iOS's background app refresh, scheduled by the app.
    override val push: PushChannel? get() = IosPush
    override val checksInBackground: Boolean get() = true

    // The reading reminder: iOS keeps and shows it at the time, with no network and WordPerch closed.
    override val remindsLocally: Boolean get() = true
    override fun scheduleReminders(at: List<Long>, title: String, body: String) {
        val center = UNUserNotificationCenter.currentNotificationCenter()
        center.removePendingNotificationRequestsWithIdentifiers((0 until 8).map { "reminder-$it" })
        val now = kotlin.time.Clock.System.now().epochSeconds
        at.take(8).forEachIndexed { i, seconds ->
            val wait = (seconds - now).toDouble()
            if (wait < 1) return@forEachIndexed
            val content = UNMutableNotificationContent().apply { setTitle(title); setBody(body) }
            val trigger = platform.UserNotifications.UNTimeIntervalNotificationTrigger.triggerWithTimeInterval(wait, repeats = false)
            center.addNotificationRequest(UNNotificationRequest.requestWithIdentifier("reminder-$i", content, trigger), null)
        }
    }
}

/** Alerts are raised while WordPerch is open, so iOS is asked to show them in the foreground too. */
/** The window a provider's sign-in page is shown over: the app's own key window. */
private class SignInAnchor : NSObject(), platform.AuthenticationServices.ASWebAuthenticationPresentationContextProvidingProtocol {
    override fun presentationAnchorForWebAuthenticationSession(session: platform.AuthenticationServices.ASWebAuthenticationSession) =
        UIApplication.sharedApplication.keyWindow ?: platform.UIKit.UIWindow()
}

private class ShowWhileOpen : NSObject(), UNUserNotificationCenterDelegateProtocol {
    override fun userNotificationCenter(
        center: UNUserNotificationCenter,
        willPresentNotification: UNNotification,
        withCompletionHandler: (UNNotificationPresentationOptions) -> Unit,
    ) = withCompletionHandler(UNNotificationPresentationOptionBanner or UNNotificationPresentationOptionList)
}

/** Held here because the notification center keeps its delegate weakly. */
private val showWhileOpen = ShowWhileOpen()

@OptIn(kotlin.experimental.ExperimentalNativeApi::class)
private val model by lazy {
    AppModel(IosPlatform(), MainScope()).also { model ->
        // Development builds: launching with `-wpTour library` opens a screen directly, for screenshot tours.
        if (kotlin.native.Platform.isDebugBinary) {
            NSUserDefaults.standardUserDefaults.stringForKey("wpTour")?.let { model.tour = it }
        }
    }
}

/** The whole app as one view controller; the SwiftUI host shows it full screen. */
@Suppress("FunctionName", "unused")
fun MainViewController(): UIViewController = ComposeUIViewController { WordPerchApp(model) }
