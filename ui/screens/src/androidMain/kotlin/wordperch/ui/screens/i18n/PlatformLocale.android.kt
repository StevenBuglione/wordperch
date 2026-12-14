package wordperch.ui.screens.i18n

import android.content.res.Configuration
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration

private val deviceLocale: java.util.Locale = java.util.Locale.getDefault()

internal actual fun applyPlatformLocale(tag: String?) {
    java.util.Locale.setDefault(tag?.let(java.util.Locale::forLanguageTag) ?: deviceLocale)
}

/** Compose resources read the language from the composition's configuration on Android. */
@Composable
internal actual fun ProvidePlatformLocale(tag: String?, content: @Composable () -> Unit) {
    val base = LocalConfiguration.current
    if (tag == null) return content()
    val configuration = remember(base, tag) { Configuration(base).apply { setLocale(java.util.Locale.forLanguageTag(tag)) } }
    CompositionLocalProvider(LocalConfiguration provides configuration, content = content)
}
