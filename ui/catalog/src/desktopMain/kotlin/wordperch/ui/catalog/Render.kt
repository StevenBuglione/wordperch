package wordperch.ui.catalog

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.printToString
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.jetbrains.skia.EncodedImageFormat
import wordperch.client.MemoryStore
import wordperch.client.StoredCookies
import wordperch.client.WordPerchClient
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.CoverSize
import wordperch.ui.kit.NavTab
import wordperch.ui.kit.SettingTrailing
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpAvatar
import wordperch.ui.kit.WpBanner
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCard
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpListRow
import wordperch.ui.kit.WpNavPill
import wordperch.ui.kit.WpPopover
import wordperch.ui.kit.WpProgress
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpSettingsRow
import wordperch.ui.kit.WpSkeleton
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpSwitch
import wordperch.ui.kit.WpTabBar
import wordperch.ui.kit.WpText
import wordperch.ui.kit.WpTheme
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Platform
import wordperch.ui.screens.Route
import wordperch.ui.screens.WordPerchApp
import wordperch.ui.tokens.Device
import wordperch.ui.tokens.Mode
import java.io.File
import javax.imageio.ImageIO

/** A board size from the prototype, in points; screens render at 1× to compare with its PNG exports. */
private class Size(val width: Int, val height: Int)

private val sizes = mapOf(
    Device.PHONE to Size(402, 874),
    Device.TABLET to Size(1194, 834),
    Device.TV to Size(1920, 1080),
)

/** Every frame the live review renders (WP_LIVE): the parity sizes plus phone landscape and the web. */
private val liveFrames = listOf(
    "phone" to (Device.PHONE to Size(402, 874)),
    "phone-landscape" to (Device.PHONE to Size(874, 402)),
    "tablet" to (Device.TABLET to Size(1194, 834)),
    "tv" to (Device.TV to Size(1920, 1080)),
    "web" to (Device.WEB to Size(1440, 900)),
)

/** The prototype's status bar and home indicator: iPhone 17 Pro and iPad Pro 11-inch. */
private fun safeArea(size: Size) = when (size.width) {
    402 -> androidx.compose.foundation.layout.WindowInsets(top = 54.dp, bottom = 34.dp)
    874 -> androidx.compose.foundation.layout.WindowInsets(left = 54.dp, right = 54.dp, bottom = 21.dp)
    1194 -> androidx.compose.foundation.layout.WindowInsets(top = 32.dp, bottom = 20.dp)
    else -> androidx.compose.foundation.layout.WindowInsets(0, 0, 0, 0)
}

/** One built screen: the parity key it is compared under, and how to reach it from launch. */
private class Shot(
    val key: String,
    val signedIn: Boolean = true,
    val state: ServerState = ServerState.ANSWERS,
    /** A tap at this point of the screen, as a fraction of its size, once the screen has loaded. */
    val tap: Pair<Float, Float>? = null,
    /** After the tap, controls clicked in turn by their label or text (opening a menu, then a row in it). */
    val clicks: List<String> = emptyList(),
    /** Text typed into the screen's first text field once it has loaded, per device ("tv", "phone", "tablet"). */
    val type: Map<String, String> = emptyMap(),
    val steps: (AppModel) -> Unit = {},
)

private val shots = listOf(
    Shot("home"),
    Shot("library") { it.tab("library") },
    Shot("search", type = mapOf("phone" to "dun", "tablet" to "dun", "tv" to "andy")) { it.tab("search") },
    Shot("notebook") { it.tab("notebook") },
    Shot("book") { it.open(Route.Book("75", "Dune")) },
    Shot("reader") { it.open(Route.Reader("75", "Dune")) },
    Shot("reader-controls", tap = 0.5f to 0.45f) { it.open(Route.Reader("75", "Dune")) },
    Shot("settings") { it.tab("settings") },
    Shot("sign-in", signedIn = false),
    Shot("errors", state = ServerState.UNREACHABLE),
    Shot("loading", state = ServerState.SLOW),
    // The reader's modes, for the live review.
    Shot("focus") { it.tour = "reader:75:focus" },
    Shot("focus-paused", tap = 0.5f to 0.5f) { it.tour = "reader:75:focus" },
    Shot("listen") { it.tour = "reader:75:listen" },
    Shot("page-menu", tap = 0.5f to 0.45f, clicks = listOf("Display")) { it.open(Route.Reader("75", "Dune")) },
    Shot("page-menu-layout", tap = 0.5f to 0.45f, clicks = listOf("Display", "Layout")) { it.open(Route.Reader("75", "Dune")) },
    Shot("page-more", tap = 0.5f to 0.45f, clicks = listOf("More")) { it.open(Route.Reader("75", "Dune")) },
    Shot("focus-menu", tap = 0.5f to 0.5f, clicks = listOf("Settings")) { it.tour = "reader:75:focus" },
    Shot("chapter-end") { it.tour = "debrief:75:4" },
)

internal class FakePlatform(override val device: Device, private val server: FakeServer) : Platform {
    // A device that has been set up: past its first-run Welcome, as the prototype boards show it.
    override val store = MemoryStore().also { it.put("server", "https://books.example.com"); it.put("welcomed", "1") }
    override val deviceName = "Living room TV"
    override fun openUrl(url: String) = Unit
    override fun client(server: String, cookies: StoredCookies) = WordPerchClient(server, cookies, this.server.client())
}

/**
 * Renders the kit sheets and every built screen. Arguments: the output folder, the fixture file,
 * and optionally a folder of cover images named by book id.
 */
fun main(args: Array<String>) {
    val out = File(args.getOrNull(0) ?: "build/catalog").apply { mkdirs() }
    val fixture = Fixture.load(File(args.getOrNull(1) ?: "design/fixtures/sample.json"))
    val covers = args.getOrNull(2)?.let(::File)?.takeIf { it.isDirectory }
    val only = System.getenv("WP_PARITY_ONLY")?.split(',')?.toSet()
    // The live review: only the shots asked for, in every frame including phone landscape and the web.
    if (System.getenv("WP_LIVE") != null) {
        for ((frame, ds) in liveFrames) {
            val (device, size) = ds
            for (shot in shots) {
                if (only != null && shot.key !in only) continue
                val server = FakeServer(fixture, covers, shot.state, shot.signedIn)
                renderScreen(out, "$frame-${shot.key}", size, server, shot) { scope -> AppModel(FakePlatform(device, server), scope) }
            }
        }
        kotlin.system.exitProcess(0)
    }
    if (only == null) renderKitSheets(out)
    for ((device, size) in sizes) {
        for (shot in shots) {
            val name = "${device.name.lowercase()}-${shot.key}"
            if (only != null && shot.key !in only && name !in only) continue
            val server = FakeServer(fixture, covers, shot.state, shot.signedIn)
            renderScreen(out, name, size, server, shot) { scope -> AppModel(FakePlatform(device, server), scope) }
        }
    }
    kotlin.system.exitProcess(0)
}

@OptIn(ExperimentalTestApi::class)
private fun renderScreen(out: File, name: String, size: Size, server: FakeServer, shot: Shot, make: (CoroutineScope) -> AppModel) {
    runDesktopComposeUiTest(size.width, size.height) {
        // The model runs on the composition's scope, so its work advances with the test clock.
        var made: AppModel? = null
        setContent {
            val scope = androidx.compose.runtime.rememberCoroutineScope()
            val model = androidx.compose.runtime.remember { make(scope).also { made = it } }
            androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.screens.LocalSafeInsets provides safeArea(size)) { WordPerchApp(model) }
        }
        val model = made!!
        waitUntil(timeoutMillis = 20_000) { !model.starting || shot.state == ServerState.SLOW }
        if (shot.state == ServerState.SLOW) Thread.sleep(600)
        // Start-up against a server that fails at once ends inside the first frame, and that change
        // is not redrawn here: run it again from the UI thread so the screen after start-up composes.
        if (shot.state == ServerState.UNREACHABLE || !shot.signedIn) {
            runOnUiThread { model.retry() }
            mainClock.advanceTimeBy(100)
            waitForIdle()
        }
        runOnUiThread {
            // Re-post the launch route from the UI thread: in this harness the first route change,
            // made while starting, does not always schedule a redraw.
            model.stack.add(model.stack.removeAt(model.stack.lastIndex))
            shot.steps(model)
        }
        // Screens load through coroutines that run as the test clock moves: advance it until the
        // fake server has been quiet for a while, so requests finished and covers decoded.
        var calm = 0
        val deadline = System.currentTimeMillis() + 20_000
        while (System.currentTimeMillis() < deadline && calm < 12) {
            // The model writes state from background coroutines; publish those writes to the UI.
            androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
            mainClock.advanceTimeBy(100)
            waitForIdle()
            Thread.sleep(40)
            calm = if (server.quiet()) calm + 1 else 0
        }
        // Lazy lists lay out items that arrived late on a later frame: publish and draw a few more before capturing.
        repeat(6) {
            androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
            mainClock.advanceTimeBy(250)
            waitForIdle()
        }
        val device = when (size.width) { 402, 874 -> "phone"; 1194 -> "tablet"; else -> "tv" }
        shot.type[device]?.let { text ->
            // Through the accessibility action, as voice input would: it works on fields that only
            // take text that way (the TV's letter-grid search) as well as on ordinary ones.
            onAllNodes(androidx.compose.ui.test.hasSetTextAction()).onFirst()
                .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.SetText) { it(androidx.compose.ui.text.AnnotatedString(text)) }
            var quiet = 0
            val until = System.currentTimeMillis() + 20_000
            while (System.currentTimeMillis() < until && quiet < 12) {
                androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                mainClock.advanceTimeBy(100)
                waitForIdle()
                Thread.sleep(40)
                quiet = if (server.quiet()) quiet + 1 else 0
            }
            mainClock.advanceTimeBy(1500)
            waitForIdle()
        }
        shot.tap?.let { (fx, fy) ->
            onRoot().performTouchInput { click(androidx.compose.ui.geometry.Offset(width * fx, height * fy)) }
            mainClock.advanceTimeBy(1000)
            waitForIdle()
        }
        for (label in shot.clicks) {
            onAllNodes(androidx.compose.ui.test.hasContentDescription(label) or androidx.compose.ui.test.hasText(label)).onFirst().performClick()
            mainClock.advanceTimeBy(1000)
            waitForIdle()
        }
        if (System.getenv("WP_PARITY_TREE") != null) println(onRoot(useUnmergedTree = true).printToString(6))
        val image = onRoot().captureToImage().toAwtImage()
        ImageIO.write(image, "png", File(out, "$name.png"))
        val texts = ArrayList<kotlinx.serialization.json.JsonObject>()
        collectTexts(onRoot(useUnmergedTree = true).fetchSemanticsNode(), texts)
        File(out, "$name.json").writeText(JsonArray(texts).toString())
        println("rendered $name (${texts.size} texts) route=${model.route} starting=${model.starting} requests=${server.log}")
    }
}

private val measurer by lazy {
    androidx.compose.ui.text.TextMeasurer(
        androidx.compose.ui.text.font.createFontFamilyResolver(), Density(1f), androidx.compose.ui.unit.LayoutDirection.Ltr,
    )
}

/** Half the space a set line height adds around the font's own line, in pixels. */
private fun halfLeading(layout: TextLayoutResult): Float {
    val style = layout.layoutInput.style
    if (!style.lineHeight.isSpecified) return 0f
    val set = layout.getLineBottom(0) - layout.getLineTop(0)
    val natural = measurer.measure("Hg", style.copy(lineHeight = androidx.compose.ui.unit.TextUnit.Unspecified, lineHeightStyle = null),
        density = layout.layoutInput.density).size.height.toFloat()
    // Negative when the set height is tighter than the font: the browser's glyph box then overflows the line.
    return (set - natural) / 2
}

/** Every visible text with its tight bounds and style, the same fields the prototype's HTML gives. */
private fun collectTexts(node: SemanticsNode, out: MutableList<kotlinx.serialization.json.JsonObject>) {
    val text = node.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }
        ?: node.config.getOrNull(SemanticsProperties.EditableText)?.text
    if (!text.isNullOrBlank()) {
        val layouts = ArrayList<TextLayoutResult>()
        node.config.getOrNull(SemanticsActions.GetTextLayoutResult)?.action?.invoke(layouts)
        val layout = layouts.firstOrNull()
        val origin = node.positionInRoot
        val clip = node.boundsInRoot
        if (clip.width > 0 && clip.height > 0) {
            var left = clip.left; var top = clip.top; var right = clip.right; var bottom = clip.bottom
            if (layout != null && layout.lineCount > 0) {
                left = Float.MAX_VALUE; right = -Float.MAX_VALUE
                for (line in 0 until layout.lineCount) {
                    left = minOf(left, origin.x + layout.getLineLeft(line))
                    right = maxOf(right, origin.x + layout.getLineRight(line))
                }
                // Centred text can be laid out wider than its node; keep the line inside the node.
                val width = right - left
                if (right > clip.right + 1 || left < clip.left - 1) {
                    left = clip.left + (clip.width - width).coerceAtLeast(0f) / 2
                    right = left + width
                }
                // A browser reports a text's glyph box, without the leading a line height adds.
                val leading = halfLeading(layout)
                top = origin.y + layout.getLineTop(0) + leading
                bottom = origin.y + layout.getLineBottom(layout.lineCount - 1) - leading
                left = left.coerceAtLeast(clip.left); right = right.coerceAtMost(clip.right)
                if (leading >= 0) { top = top.coerceAtLeast(clip.top); bottom = bottom.coerceAtMost(clip.bottom) }
            }
            val style = layout?.layoutInput?.style
            val family = style?.fontFamily?.toString().orEmpty()
            out.add(buildJsonObject {
                put("text", text.trim())
                put("x", left); put("y", top); put("w", right - left); put("h", bottom - top)
                style?.let {
                    put("size", it.fontSize.value)
                    put("weight", (it.fontWeight ?: FontWeight.Normal).weight)
                    put("family", if (family.contains("newsreader", true)) "Newsreader" else "Inter")
                    put("italic", it.fontStyle == androidx.compose.ui.text.font.FontStyle.Italic)
                    val c = it.color.toArgb()
                    put("color", "rgb(${(c shr 16) and 255}, ${(c shr 8) and 255}, ${c and 255})")
                }
            })
        }
    }
    node.children.forEach { collectTexts(it, out) }
}

private fun renderKitSheets(out: File) {
    for ((device, size) in sizes) {
        val tag = device.name.lowercase()
        for (mode in listOf(Mode.DARK, Mode.PAPER)) {
            val density = if (device == Device.TV) 1f else 2f
            val w = size.width
            val h = if (device == Device.TV) 1500 else 1700
            val scene = ImageComposeScene((w * density).toInt(), (h * density).toInt(), Density(density)) {
                WpTheme(device, mode) { KitSheet() }
            }
            var time = 0L
            repeat(12) { scene.render(time); time += 50_000_000; Thread.sleep(30) }
            File(out, "kit-$tag-${mode.name.lowercase()}.png").writeBytes(scene.render(time).encodeToData(EncodedImageFormat.PNG)!!.bytes)
            scene.close()
            println("rendered kit-$tag-${mode.name.lowercase()}")
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun KitSheet() {
    val gap = wp.sizes.spaceGapStack.dp
    Column(
        Modifier.fillMaxSize().background(wp.colors.canvas).padding(wp.sizes.spaceMarginX.dp, 32.dp),
        verticalArrangement = Arrangement.spacedBy(gap),
    ) {
        WpText("${wp.device.name.lowercase()} · ${wp.mode.name.lowercase()}", wp.sizes.typeSmallSize, wp.colors.text3)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            WpButton("Continue reading", {}, icon = WpIcons.play)
            WpButton("Details", {}, kind = ButtonKind.SECONDARY)
            WpButton("Later", {}, kind = ButtonKind.DIMMED)
            WpChip("Reading", true, {}, count = 4)
            WpChip("Finished", false, {}, count = 12)
            WpSwitch(true)
            WpSwitch(false)
            WpAvatar("Ada Lovelace")
        }
        WpSegmented(listOf("Publication", "Chronological", "Author"), 0, {})
        WpField(rememberTextFieldState(), "Search 412 series", Modifier.width(if (wp.isTv) 880.dp else 362.dp))
        Column(Modifier.width(if (wp.isTv) 880.dp else 362.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpListRow("Dune", "Frank Herbert, Chapter 7", {}, selected = true, cover = {})
            WpListRow("Middlemarch", "George Eliot, Chapter 2", {}, cover = {})
            WpSkeleton()
            WpSettingsRow("Text size", SettingTrailing.Chevron("Medium"), description = "Applies to every book", onClick = {})
            WpSettingsRow("Words follow the voice", SettingTrailing.Switch(true), onClick = {})
            WpProgress(0.38f, "Chapter 7, about 8 hours left")
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            WpCover("Dune")
            WpCover("Middlemarch", size = CoverSize.HERO)
            WpCard(Modifier.width(if (wp.isTv) 400.dp else 220.dp), label = "2 minute recap") {
                WpText("Chapter 6 in three moments.", wp.sizes.typeBodySize, wp.colors.text1, book = true)
            }
            if (!wp.isPhone) WpPopover("Sleep timer", listOf("End of chapter", "15 minutes", "30 minutes"), 0, {})
        }
        WpBanner("Offline. 2 notes will sync when you reconnect.")
        WpStateBlock(WpIcons.wifiOff, "Can’t reach your server", "Home Library isn’t answering. Your downloaded books still work.",
            primary = StateAction("Try again", {}), secondary = StateAction("Read offline", {}), footnote = "Last synced today at 9:41")
        val tabs = listOf(NavTab("home", "Home", WpIcons.house), NavTab("library", "Library", WpIcons.library),
            NavTab("search", "Search", WpIcons.search), NavTab("notebook", "Notebook", WpIcons.notebookPen))
        if (wp.isPhone) WpTabBar(tabs, "home", {}) else WpNavPill(tabs, "home", {})
    }
}
