package wordperch.ui.screens.i18n

import androidx.compose.runtime.Composable

private val deviceLocale: java.util.Locale = java.util.Locale.getDefault()

internal actual fun applyPlatformLocale(tag: String?) {
    java.util.Locale.setDefault(tag?.let(java.util.Locale::forLanguageTag) ?: deviceLocale)
}

@Composable
internal actual fun ProvidePlatformLocale(tag: String?, content: @Composable () -> Unit) = content()
