package wordperch.ui.screens.i18n

import androidx.compose.runtime.Composable

/** The browser's languages, which Compose resources read, answer with the reader's choice; null restores them. */
private fun setNavigatorLanguage(tag: String?): Unit = js("""{
    if (tag === null) { delete navigator.languages; delete navigator.language; return; }
    Object.defineProperty(navigator, 'languages', { get: () => [tag], configurable: true });
    Object.defineProperty(navigator, 'language', { get: () => tag, configurable: true });
}""")

internal actual fun applyPlatformLocale(tag: String?) = setNavigatorLanguage(tag)

@Composable
internal actual fun ProvidePlatformLocale(tag: String?, content: @Composable () -> Unit) = content()
