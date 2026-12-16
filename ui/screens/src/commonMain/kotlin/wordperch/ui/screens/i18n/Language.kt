package wordperch.ui.screens.i18n

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.intl.Locale
import androidx.compose.ui.unit.LayoutDirection
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import org.jetbrains.compose.resources.PluralStringResource
import org.jetbrains.compose.resources.StringArrayResource
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.getPluralString
import org.jetbrains.compose.resources.getString
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.allStringResources

/*
 * The interface's language (#139). English is the source: every string is written in English in
 * shared/i18n/screens/values, and each other language sits beside it in values-<language>. A string a language
 * lacks shows in English. Readers' books, notes and AI answers are never translated.
 */

/** A language the interface is offered in, by its BCP 47 [tag], named in that language. */
@Immutable
class UiLanguage(val tag: String, val name: String, val pseudo: Boolean = false)

/**
 * The languages a reader can choose in Settings. The pseudo-locale (accented and about a third longer) is for
 * development builds and the Playground, to show text that doesn't fit or wasn't extracted.
 */
val uiLanguages: List<UiLanguage> = listOf(
    UiLanguage("en", "English"),
    UiLanguage("es", "Español"),
    UiLanguage("en-XA", "Ëñĝļîšĥ (pseudo)", pseudo = true), // i18n-ignore: named in itself
)

/**
 * The string catalogs in ui/screens' composeResources, one strings_<name>.xml per area. tools/i18n/catalog check
 * keeps this list matching the files.
 */
internal val catalogs = listOf("common", "admin", "ai", "app", "library", "notes", "reader", "options", "settings", "study")

/** Languages written right to left. None is translated yet; the layout follows them when one is. */
private val rightToLeft = setOf("ar", "fa", "he", "ur", "yi")

/** The language and region the interface shows, such as "es" and "" or "en" and "XA". */
@Immutable
data class UiLocale(val language: String, val region: String = "") {
    val tag: String get() = if (region.isEmpty()) language else "$language-$region"
    val rtl: Boolean get() = language in rightToLeft
    val pseudo: Boolean get() = region == "XA"

    companion object {
        /** [chosen] by the reader ("es", "en-XA"), or the device's language for null or "device". */
        fun of(chosen: String?): UiLocale {
            val tag = chosen?.takeIf { it.isNotBlank() && it != "device" }
            if (tag != null) {
                val parts = tag.split('-', '_')
                return UiLocale(parts[0].lowercase(), parts.getOrNull(1)?.uppercase().orEmpty())
            }
            val device = Locale.current
            return UiLocale(device.language.ifEmpty { "en" }, device.region)
        }
    }
}

/** The interface's locale here, for dates, numbers and anything else that follows the language. */
val LocalUiLocale = staticCompositionLocalOf { UiLocale("en") }

/**
 * Every interface string in the language shown, loaded before the app draws, so code outside composition can use
 * them at once: a message set in a catch block, an alert's text, a value a function returns.
 */
internal object Words {
    private var loaded: Catalog = Catalog()
    private val cache = mutableMapOf<String, Catalog>()
    var locale: UiLocale? = null
        private set

    /**
     * Loads every string for [to]: English, then the language's own catalog over it, then the pseudo-locale's.
     * Each catalog file is read whole, once per language, rather than one string at a time.
     */
    suspend fun load(to: UiLocale) {
        loaded = cache.getOrPut(to.tag) {
            Catalog().apply { for (folder in folders(to)) for (catalog in catalogs) read("$folder/strings_$catalog.commonMain.cvr", this) }
        }
        locale = to
    }

    /** The resource folders [locale] reads, most general first, as Compose resources picks them. */
    private fun folders(locale: UiLocale): List<String> = buildList {
        add("values")
        if (locale.pseudo) add("values-en-rXA")
        else if (locale.language != "en" && uiLanguages.any { it.tag == locale.language }) add("values-${locale.language}")
    }

    /** Every string, plural and list of one language, by key. A later catalog's entry replaces an earlier one's. */
    class Catalog {
        val strings = HashMap<String, String>()
        val plurals = HashMap<String, Map<String, String>>()
        val arrays = HashMap<String, List<String>>()
    }

    /**
     * Reads one compiled catalog into [into]: lines of "string|key|base64", "plurals|key|ONE:base64,OTHER:base64"
     * and "string-array|key|base64,base64".
     */
    @OptIn(ExperimentalEncodingApi::class)
    private suspend fun read(path: String, into: Catalog) {
        val bytes = try { Res.readBytes(path) } catch (_: Exception) { return }
        fun text(b64: String) = Base64.decode(b64).decodeToString()
        for (line in bytes.decodeToString().lineSequence()) {
            val parts = line.split('|')
            if (parts.size != 3) continue
            when (parts[0]) {
                "string" -> into.strings[parts[1]] = text(parts[2])
                "plurals" -> into.plurals[parts[1]] = parts[2].split(',').associate { form ->
                    form.substringBefore(':').lowercase() to text(form.substringAfter(':'))
                }
                "string-array" -> into.arrays[parts[1]] = parts[2].split(',').map(::text)
            }
        }
    }

    /** Whether the strings are loaded, so composition can read them without waiting on a file. */
    val ready: Boolean get() = locale != null

    fun get(resource: StringResource, args: Array<out Any>): String =
        format(loaded.strings[resource.key] ?: return resource.key, args)

    /**
     * [resource] for [count]. English and Spanish, the languages shipped, have only "one" (exactly 1) and "other";
     * a language with more plural forms needs its rule here (docs/contributing/translations.md).
     */
    fun plural(resource: PluralStringResource, count: Int, args: Array<out Any>): String {
        val forms = loaded.plurals[resource.key] ?: return resource.key
        val text = (if (count == 1) forms["one"] else null) ?: forms["other"] ?: forms.values.first()
        return format(text, args)
    }

    fun array(resource: StringArrayResource): List<String> = loaded.arrays[resource.key].orEmpty()

    private fun format(text: String, args: Array<out Any>): String {
        if (args.isEmpty()) return text
        return placeholder.replace(text) { m -> args.getOrNull(m.groupValues[1].toInt() - 1)?.toString() ?: m.value }
    }

    private val placeholder = Regex("""%(\d+)\$[ds]""")
}

/**
 * [resource] in the interface's language, for text made outside composition: an error message set in a catch
 * block, an alert, a value a plain function returns. In composition, use stringResource.
 */
fun tr(resource: StringResource, vararg args: Any): String = Words.get(resource, args)

/** [resource] for [count], outside composition. */
@Suppress("RedundantSuspendModifier")
suspend fun plural(resource: PluralStringResource, count: Int, vararg args: Any): String =
    if (Words.ready) Words.plural(resource, count, args) else getPluralString(resource, count, *args)

/*
 * The interface's text in composition. These read the strings loaded for the language shown, never a file: Compose
 * resources' own stringResource blocks the UI thread on a string it hasn't read yet, which can stall a frame on a
 * device and deadlock under the test clock. Reading LocalUiLocale composes the text again when the language changes.
 * Before ProvideLanguage has loaded the strings, as in a test that draws one part of a screen, Compose resources
 * answer instead.
 */

@Composable
fun stringResource(resource: StringResource, vararg args: Any): String {
    LocalUiLocale.current
    return if (Words.ready) Words.get(resource, args) else org.jetbrains.compose.resources.stringResource(resource, *args)
}

@Composable
fun pluralStringResource(resource: PluralStringResource, quantity: Int, vararg args: Any): String {
    LocalUiLocale.current
    return if (Words.ready) Words.plural(resource, quantity, args)
    else org.jetbrains.compose.resources.pluralStringResource(resource, quantity, *args)
}

@Composable
fun stringArrayResource(resource: StringArrayResource): List<String> {
    LocalUiLocale.current
    return if (Words.ready) Words.array(resource) else org.jetbrains.compose.resources.stringArrayResource(resource)
}

/**
 * Points the platform's own locale at [tag], or back at the device's for null. Compose resources read it there:
 * the JVM's default locale, Android's configuration, iOS's AppleLanguages and the browser's navigator.languages.
 */
internal expect fun applyPlatformLocale(tag: String?)

/** Whatever the platform needs inside composition for [tag] to take effect, such as Android's configuration. */
@Composable
internal expect fun ProvidePlatformLocale(tag: String?, content: @Composable () -> Unit)

/**
 * Shows [content] in the language [chosen] by the reader, or the device's when it's null or "device": its
 * strings, its layout direction and its formats. Changing the language composes the app again from here.
 */
@Composable
fun ProvideLanguage(chosen: String?, content: @Composable () -> Unit) {
    val tag = chosen?.takeIf { it.isNotBlank() && it != "device" }
    val locale = remember(tag) {
        applyPlatformLocale(tag)
        UiLocale.of(tag)
    }
    ProvidePlatformLocale(tag) {
        key(locale) {
            // Text made outside composition reads the loaded strings, so the app draws once they're in this language.
            var ready by remember { mutableStateOf(Words.locale == locale) }
            LaunchedEffect(Unit) {
                Words.load(locale)
                ready = true
            }
            if (ready) CompositionLocalProvider(
                LocalUiLocale provides locale,
                LocalLayoutDirection provides if (locale.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr,
                content = content,
            )
        }
    }
}
