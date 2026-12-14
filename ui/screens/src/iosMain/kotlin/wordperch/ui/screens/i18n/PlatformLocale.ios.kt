package wordperch.ui.screens.i18n

import androidx.compose.runtime.Composable
import platform.Foundation.NSUserDefaults

/** iOS reads the app's languages from AppleLanguages; removing it returns to the device's. */
internal actual fun applyPlatformLocale(tag: String?) {
    val defaults = NSUserDefaults.standardUserDefaults
    if (tag == null) defaults.removeObjectForKey("AppleLanguages") else defaults.setObject(listOf(tag), forKey = "AppleLanguages")
}

@Composable
internal actual fun ProvidePlatformLocale(tag: String?, content: @Composable () -> Unit) = content()
