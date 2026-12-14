package wordperch.ui.screens

import platform.Foundation.NSSelectorFromString
import platform.UIKit.UIApplication
import platform.UIKit.UIDevice
import platform.UIKit.UIDeviceOrientation
import platform.UIKit.UIInterfaceOrientationMaskLandscapeLeft
import platform.UIKit.UIInterfaceOrientationMaskLandscapeRight
import platform.UIKit.UIInterfaceOrientationMaskPortrait
import platform.UIKit.UIWindow
import platform.UIKit.UIWindowScene
import platform.UIKit.UIWindowSceneGeometryPreferencesIOS

/** Whether the reader holds the iPhone upright (the reader's Orientation set to Portrait). */
private var upright = false

/** Asked by the app delegate whenever iOS decides which way the iPhone may turn. */
@Suppress("unused")
fun readerHoldsUpright(): Boolean = upright

/** Holds the iPhone upright while the reader asks for it, and lets it turn again afterwards. */
@OptIn(kotlinx.cinterop.ExperimentalForeignApi::class)
internal fun holdUpright(on: Boolean) {
    if (upright == on) return
    upright = on
    UIApplication.sharedApplication.connectedScenes.forEach { each ->
        val scene = each as? UIWindowScene ?: return@forEach
        // UIKit's setNeedsUpdateOfSupportedInterfaceOrientations (iOS 16), which Kotlin's UIKit bindings leave out.
        val update = NSSelectorFromString("setNeedsUpdateOfSupportedInterfaceOrientations")
        scene.windows.forEach { window ->
            (window as? UIWindow)?.rootViewController?.takeIf { it.respondsToSelector(update) }?.performSelector(update)
        }
        // Turn now to match how the iPhone is held, rather than waiting for the next turn:
        // upright when held, or sideways again when let go while the iPhone lies sideways.
        val now = if (on) UIInterfaceOrientationMaskPortrait else when (UIDevice.currentDevice.orientation) {
            // The device's left is the screen's right: its home side is then on the right.
            UIDeviceOrientation.UIDeviceOrientationLandscapeLeft -> UIInterfaceOrientationMaskLandscapeRight
            UIDeviceOrientation.UIDeviceOrientationLandscapeRight -> UIInterfaceOrientationMaskLandscapeLeft
            else -> null
        }
        if (now != null) scene.requestGeometryUpdateWithPreferences(UIWindowSceneGeometryPreferencesIOS(now), null)
    }
}
