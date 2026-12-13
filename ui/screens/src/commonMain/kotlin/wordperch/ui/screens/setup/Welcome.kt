package wordperch.ui.screens.setup

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Session
import wordperch.ui.screens.reader.ReadMode
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.tokens.Mode

/** How the reader likes to read: the Home button opens a book this way. Kept on the device. */
internal object ReadingWay {
    const val KEY = "reader.way"
    val ways = listOf("focus" to "Focus", "listen" to "Listen", "read" to "Page")
    fun resolve(preference: String?, book: String? = null): String {
        fun valid(key: String?) = key?.takeIf { value -> ways.any { it.first == value } }
        return valid(book) ?: valid(preference) ?: "read"
    }

    fun of(model: AppModel) = resolve(model.platform.store.get(KEY))

    private fun key(model: AppModel, id: String): String {
        val reader = when (val s = model.session) {
            is Session.Reader -> s.profile.id
            is Session.Display -> s.device.id
            else -> "offline"
        }
        return "reader.mode.$reader.$id"
    }

    fun forBook(model: AppModel, id: String) = resolve(of(model), model.platform.store.get(key(model, id)))

    fun choose(model: AppModel, id: String, mode: ReadMode) {
        model.platform.store.put(key(model, id), when (mode) {
            ReadMode.FOCUS -> "focus"
            ReadMode.LISTEN -> "listen"
            ReadMode.PAGE -> "read"
        })
    }
}

/** Whether this device still owes the reader its welcome: once, after the first sign-in on a phone, tablet or browser. */
internal fun AppModel.needsWelcome() = !isTv && session is Session.Reader && !welcomed && !tourHidesWelcome

private val welcomeModes = listOf(Mode.DARK to "Dark", Mode.PAPER to "Paper", Mode.CONTRAST to "High contrast")
private val welcomeSizes = listOf("Small" to 0.92f, "Medium" to 1f, "Large" to 1.2f, "Larger" to 1.35f)

/** First launch: the theme, the size of book text, and how the reader likes to read. Everything here is in Settings later. */
@Composable
fun WelcomeScreen(model: AppModel, done: () -> Unit) {
    val c = wp.colors
    val store = model.platform.store
    val look = remember { ReaderLook(store) }
    val name = (model.session as? Session.Reader)?.profile?.name?.substringBefore(' ')?.replaceFirstChar { it.uppercase() }.orEmpty()
    val way = remember { androidx.compose.runtime.mutableStateOf(ReadingWay.of(model)) }
    val short = LocalShortPhone.current
    val edge = if (short) 12.dp else if (wp.isPhone) 32.dp else 64.dp
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.widthIn(max = 560.dp).fillMaxWidth().padding(horizontal = 24.dp, vertical = edge),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(if (short) 16.dp else 24.dp)) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpText(if (name.isNotBlank()) "Welcome, $name" else "Welcome", if (short) 28f else 40f, c.text1, Modifier.semantics { heading() },
                        weight = FontWeight.Medium, book = true, lineHeight = 1.1f)
                    if (!short) WpText("Three choices to make WordPerch yours on this device. You can change any of them in Settings.", 17f, c.text2, lineHeight = 1.45f)
                }
                Choice("Open books in", "Focus and Listen wait for you to press Play.") {
                    WpSegmented(ReadingWay.ways.map { it.second }, ReadingWay.ways.indexOfFirst { it.first == way.value }, {
                        way.value = ReadingWay.ways[it].first
                        store.put(ReadingWay.KEY, way.value)
                    })
                }
                Choice("Theme", "How the app looks.") {
                    WpSegmented(welcomeModes.map { it.second }, welcomeModes.indexOfFirst { it.first == model.mode }.coerceAtLeast(0), { model.setTheme(welcomeModes[it].first) })
                }
                Choice("Text size", "How large book text is in the reader.") {
                    val at = welcomeSizes.indexOfFirst { kotlin.math.abs(it.second - look.scale) < 0.01f }.takeIf { it >= 0 } ?: 1
                    WpSegmented(welcomeSizes.map { it.first }, at, { look.scale(welcomeSizes[it].second) })
                    WpText("The quiet hour before anyone else was awake was the best time to read.", 17f * look.scale, c.text1, book = true, lineHeight = 1.5f)
                }
            }
            WpButton("Start reading", { model.welcomed(true); done() }, Modifier.fillMaxWidth(), lifted = true)
        }
    }
}

@Composable
private fun Choice(title: String, body: String, content: @Composable () -> Unit) {
    val c = wp.colors
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText(title, 15f, c.text1, weight = FontWeight.SemiBold)
        WpText(body, 14f, c.text3)
        content()
    }
}
