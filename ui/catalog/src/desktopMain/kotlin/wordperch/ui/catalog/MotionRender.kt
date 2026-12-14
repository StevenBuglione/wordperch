package wordperch.ui.catalog

import androidx.compose.ui.test.click
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.onFirst
import wordperch.ui.tokens.Motion
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import java.awt.RenderingHints
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Route
import wordperch.ui.tokens.Device

/**
 * The shelf-to-reader motion record (#75): ./gradlew :ui:catalog:renderMotion
 *
 * Each journey runs on the test clock in 16 ms frames (60 fps), at phone, tablet, TV and web sizes, with
 * and without Reduce Motion. For every frame it keeps a picture, and from the pictures it measures:
 *
 * - **response**: the first frame after the input that differs from the frame before it;
 * - **settle**: the time after which no frame changes for at least 320 ms;
 * - **luminance excursion**: how far the screen's mean brightness leaves the range between its first and
 *   last frame, the signature of a flash (0–255);
 * - **late change**: the share of pixels that still change between the settled frame and one taken a
 *   further 1.2 s later, as loading finishes: a layout jump or late pop-in;
 * - **return mismatch**: after a return, the share of pixels that differ from the screen before the
 *   journey began, where scroll and the cover's place should be exactly as they were.
 *
 * These are renderer observations, not device timing: the clock is the test clock, and frame cost on a
 * device is not represented. Output: build/motion/<frame>-<mode>-<journey>.png contact sheets and
 * build/motion/motion.json, a summary [MotionRecord] per journey.
 */
private val motionFrames = listOf(
    Triple("phone", Device.PHONE, 402 to 874),
    Triple("tablet", Device.TABLET, 1194 to 834),
    Triple("tv", Device.TV, 1920 to 1080),
    Triple("web", Device.WEB, 1440 to 900),
)

private const val FRAME = 16L
private const val STILL = 320L
private val SHEET_AT = listOf(0L, 16L, 48L, 96L, 160L, 240L, 320L, 400L, 496L, 640L)

internal class MotionRecord(
    val frame: String, val mode: String, val journey: String,
    val responseMs: Long?, val settleMs: Long?, val excursion: Int, val lateChange: Double, val returnMismatch: Double?,
    /** Mean brightness of each 16 ms frame, from the frame before the input. */
    val luma: List<Int> = emptyList(),
) {
    fun json() = buildString {
        append("{\"frame\":\"$frame\",\"mode\":\"$mode\",\"journey\":\"$journey\",\"responseMs\":$responseMs,\"settleMs\":$settleMs,")
        append("\"excursion\":$excursion,\"lateChange\":${"%.4f".format(lateChange)},\"returnMismatch\":${returnMismatch?.let { "%.4f".format(it) }},\"luma\":$luma}")
    }
}

@OptIn(ExperimentalTestApi::class)
fun main(args: Array<String>) {
    // A TV frame keeps about 900 full-size pictures, which takes a little over five minutes.
    System.setProperty("kotlinx.coroutines.test.default_timeout", "15m")
    val out = File(args.getOrNull(0) ?: "build/motion").apply { mkdirs() }
    val fixture = Fixture.load(File(args.getOrNull(1) ?: "design/fixtures/sample.json"))
    val only = System.getenv("WP_MOTION_ONLY")?.split(',')?.toSet()
    /** "normal", "slow" (covers held until mid-journey) and "missing" (no artwork); all by default. */
    val cases = System.getenv("WP_MOTION_CASES")?.split(',')?.toSet()
    val records = mutableListOf<MotionRecord>()
    for ((frame, device, size) in motionFrames) {
        if (only != null && frame !in only) continue
        for (reduced in listOf(false, true)) for (covers in listOf<String?>(null, "slow", "missing")) {
            if (cases != null && (covers ?: "normal") !in cases) continue
            val mode = if (reduced) "reduced" else "full"
            val server = FakeServer(fixture, null).apply { coverLoader = covers }
            runDesktopComposeUiTest(size.first, size.second) {
                var made: AppModel? = null
                setContent {
                    val scope = androidx.compose.runtime.rememberCoroutineScope()
                    val model = androidx.compose.runtime.remember { AppModel(FakePlatform(device, server, "motion"), scope).also { made = it } }
                    androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalSafeInsets provides insets(size.first)) { PreviewApp(model) }
                }
                val model = made!!
                waitUntil(timeoutMillis = 20_000) { !model.starting }
                runOnUiThread {
                    model.reduceMotion(reduced)
                    model.tab("library")
                }
                fun settleLoading() {
                    var calm = 0
                    val deadline = System.currentTimeMillis() + 20_000
                    while (System.currentTimeMillis() < deadline && calm < 10) {
                        androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                        mainClock.advanceTimeBy(100)
                        waitForIdle()
                        Thread.sleep(30)
                        calm = if (server.quiet()) calm + 1 else 0
                    }
                    repeat(6) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(200); waitForIdle() }
                }
                settleLoading()
                mainClock.autoAdvance = false
                fun shot(): BufferedImage = onRoot().captureToImage().toAwtImage()
                /** Runs [input] on the UI thread, then records frames until the screen has been still for [STILL] ms. */
                /** Lets the screen run for [ms] without recording it, between journeys. */
                fun idle(ms: Long) {
                    var t = 0L
                    while (t < ms) {
                        androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                        mainClock.advanceTimeBy(FRAME); waitForIdle(); Thread.sleep(6); t += FRAME
                    }
                }
                /** A control of the player, by its label, as a tap or a remote's Select would reach it. */
                fun control(label: String) = onAllNodes(androidx.compose.ui.test.hasClickAction() and
                    (androidx.compose.ui.test.hasText(label) or androidx.compose.ui.test.hasContentDescription(label)))
                fun press(label: String) {
                    control(label).onFirst().performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.OnClick)
                }
                /** Brings the reader's bar: a tap on the page, or Select on a remote. */
                fun bar() {
                    if (model.isTv) onRoot().performKeyInput { pressKey(androidx.compose.ui.input.key.Key.Enter) }
                    else onRoot().performTouchInput { click(center) }
                    idle(800)
                }
                fun journey(name: String, base: BufferedImage? = null, events: Map<Long, () -> Unit> = emptyMap(),
                    /** Whether [input] drives the test harness, as [press] does, rather than the model. */
                    harness: Boolean = false, input: () -> Unit): BufferedImage {
                    val before = shot()
                    val frames = mutableListOf(0L to before)
                    if (harness) input() else runOnUiThread { input() }
                    var t = 0L
                    var stillFor = 0L
                    while (t < 2_400 && stillFor < STILL) {
                        androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                        mainClock.advanceTimeBy(FRAME)
                        waitForIdle()
                        // The fixture server answers on its own threads: let it, as a device's network would.
                        Thread.sleep(6)
                        t += FRAME
                        events[t]?.let { runOnUiThread { it() } }
                        val image = shot()
                        stillFor = if (changed(frames.last().second, image) < 0.0005) stillFor + FRAME else 0
                        frames += t to image
                    }
                    val settled = frames.last().second
                    val settleMs = (t - stillFor).takeIf { stillFor >= STILL }
                    val response = frames.zipWithNext().firstOrNull { (a, b) -> changed(a.second, b.second) >= 0.002 }?.second?.first
                    // Loading that finishes after the motion: nothing already settled should move or pop.
                    repeat(12) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(100); waitForIdle(); Thread.sleep(20) }
                    val late = shot()
                    val luma = frames.map { luminance(it.second) }
                    val low = minOf(luma.first(), luma.last())
                    val high = maxOf(luma.first(), luma.last())
                    val excursion = luma.maxOf { maxOf(low - it, it - high, 0.0) }.toInt()
                    records += MotionRecord(frame, mode, name, response, settleMs, excursion, changed(settled, late),
                        base?.let { changed(it, late) }, luma.map { it.toInt() })
                    sheet(frames, File(out, "$frame-$mode-$name.png"))
                    return late
                }
                val book = fixture.books.first { it.id == fixture.current }
                val open = { model.open(Route.Book(book.id, book.title)) }
                val shelf = journey("settle") {}
                when (covers) {
                    null -> {
                        journey("open", input = open)
                        val page = journey("reader") { model.open(Route.Reader(book.id, book.title)) }
                        // One player for every mode (#73): a mode switch keeps the exact place, so Page comes back as it was.
                        bar()
                        journey("focus-in", harness = true) { press("Focus") }
                        journey("focus-out", base = page, harness = true) { press("Page") }
                        bar()
                        journey("listen-in", harness = true) { press("Listen") }
                        journey("listen-out", base = page, harness = true) { press("Page") }
                        journey("reader-back") { model.back() }
                        // One Back leaves either playback mode for the book page it was opened from. That page then offers
                        // Resume in the way last read, so it is checked by where Back lands rather than pixel for pixel.
                        for (mode in listOf("Focus", "Listen")) {
                            // The reader reopens in the way it was last read, where a paused player already shows its bar.
                            runOnUiThread { model.open(Route.Reader(book.id, book.title)) }
                            idle(900)
                            if (control(mode).fetchSemanticsNodes().isEmpty()) bar()
                            press(mode)
                            idle(900)
                            journey("${mode.lowercase()}-exit") { model.back() }
                            check(model.route is Route.Book) { "$frame $mode: one Back should land on the book page, was ${model.route}" }
                        }
                        journey("return", base = shelf) { model.back() }
                        journey("interrupt", base = shelf, events = mapOf(160L to { model.back() }), input = open)
                        // A double or triple tap opens the book once, and one Back returns to the shelf as it was.
                        journey("repeat-open", events = mapOf(32L to open, 64L to open), input = open)
                        journey("repeat-return", base = shelf) { model.back() }
                    }
                    // Covers that have not arrived: the move carries the stand-in, then the artwork fades in calmly.
                    "slow" -> {
                        journey("slow-open", input = open)
                        journey("slow-return", base = shelf) { model.back() }
                        journey("slow-arrive") { server.releaseCovers() }
                    }
                    else -> {
                        journey("missing-open", input = open)
                        journey("missing-return", base = shelf) { model.back() }
                    }
                }
            }
        }
    }
    File(out, "motion.json").writeText(records.joinToString(",\n", "[\n", "\n]\n") { it.json() })
    println(report(records))
    val broken = records.filter { it.journey != "settle" }.flatMap(::violations)
    broken.forEach { System.err.println("Motion standard: $it") }
    kotlin.system.exitProcess(if (broken.isEmpty()) 0 else 1)
}

/** The renderer limits in docs/tv-redesign/motion-standard.md (M7–M11). */
internal fun violations(r: MotionRecord): List<String> = buildList {
    val name = "${r.frame} ${r.mode} ${r.journey}"
    // Slow, missing and repeated journeys keep the limits of the plain journey they repeat.
    val kind = r.journey.substringAfter('-').takeIf { r.journey.substringBefore('-') in setOf("slow", "missing", "repeat") } ?: r.journey
    val settle = when {
        kind == "interrupt" -> if (r.mode == "reduced") 400L else 640L
        // Artwork that arrives late fades in (M12): no slower than a fade and the frame it arrives on.
        kind == "arrive" -> Motion.FADE + 2 * FRAME
        r.mode == "reduced" -> 240L
        // Entering Focus or Listen reveals the bar's controls on their documented delay (#73).
        kind == "focus-in" || kind == "listen-in" -> (Motion.TOOLS_DELAY + Motion.TOOLS_IN + 2 * FRAME).toLong()
        kind == "open" -> 560L
        kind == "return" -> 460L
        else -> 240L
    }
    // When late artwork arrives depends on the network, not on an input.
    if (kind != "arrive" && (r.responseMs == null || r.responseMs > 48)) add("$name responds after ${r.responseMs} ms (M10: within 48 ms)")
    // Late artwork is timed from its arrival, which the network decides.
    val settled = if (kind == "arrive") r.settleMs?.let { s -> r.responseMs?.let { s - it } } else r.settleMs
    if (settled == null || settled > settle) add("$name settles after ${settled} ms (M11: $settle ms)")
    if (r.excursion > 24) add("$name changes brightness by ${r.excursion} outside its endpoints (M7: 24)")
    if (r.lateChange > 0.001) add("$name changes ${"%.2f".format(r.lateChange * 100)}% of the screen after settling (M8)")
    if ((r.returnMismatch ?: 0.0) > 0.001) add("$name returns ${"%.2f".format(r.returnMismatch!! * 100)}% different (M9)")
}

private fun insets(width: Int) = when (width) {
    402 -> androidx.compose.foundation.layout.WindowInsets(top = 54.dp, bottom = 34.dp)
    1194 -> androidx.compose.foundation.layout.WindowInsets(top = 32.dp, bottom = 20.dp)
    else -> androidx.compose.foundation.layout.WindowInsets(0, 0, 0, 0)
}

/** The share of pixels whose colour moved by more than a rounding step. */
internal fun changed(a: BufferedImage, b: BufferedImage): Double {
    if (a.width != b.width || a.height != b.height) return 1.0
    var differing = 0L
    var total = 0L
    for (y in 0 until a.height step 2) for (x in 0 until a.width step 2) {
        val p = a.getRGB(x, y); val q = b.getRGB(x, y)
        total++
        if (kotlin.math.abs((p shr 16 and 255) - (q shr 16 and 255)) > 6 ||
            kotlin.math.abs((p shr 8 and 255) - (q shr 8 and 255)) > 6 ||
            kotlin.math.abs((p and 255) - (q and 255)) > 6) differing++
    }
    return differing.toDouble() / total
}

internal fun luminance(image: BufferedImage): Double {
    var sum = 0.0
    var n = 0
    for (y in 0 until image.height step 4) for (x in 0 until image.width step 4) {
        val p = image.getRGB(x, y)
        sum += 0.2126 * (p shr 16 and 255) + 0.7152 * (p shr 8 and 255) + 0.0722 * (p and 255)
        n++
    }
    return sum / n
}

/** The frames nearest [SHEET_AT] side by side, each labelled with its time. */
private fun sheet(frames: List<Pair<Long, BufferedImage>>, file: File) {
    val picks = SHEET_AT.mapNotNull { at -> frames.minByOrNull { kotlin.math.abs(it.first - at) }?.takeIf { kotlin.math.abs(it.first - at) <= FRAME } }
        .distinctBy { it.first } + listOf(frames.last()).filter { last -> last.first > SHEET_AT.last() }
    val first = frames.first().second
    val w = 260
    val h = (first.height * w.toDouble() / first.width).toInt()
    val out = BufferedImage(w * picks.size + 4 * (picks.size - 1), h + 22, BufferedImage.TYPE_INT_RGB)
    val g = out.createGraphics()
    g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR)
    g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
    g.color = java.awt.Color(40, 40, 40); g.fillRect(0, 0, out.width, out.height)
    picks.forEachIndexed { i, (t, image) ->
        g.drawImage(image, i * (w + 4), 22, w, h, null)
        g.color = java.awt.Color.WHITE
        g.drawString("$t ms", i * (w + 4) + 6, 15)
    }
    g.dispose()
    ImageIO.write(out, "png", file)
}

private fun report(records: List<MotionRecord>) = buildString {
    appendLine("| Frame | Mode | Journey | Response | Settle | Flash (Δ luma) | Late change | Return mismatch |")
    appendLine("| --- | --- | --- | --- | --- | --- | --- | --- |")
    for (r in records.filter { it.journey != "settle" }) appendLine("| ${r.frame} | ${r.mode} | ${r.journey} | ${r.responseMs ?: "–"} ms | ${r.settleMs ?: ">2400"} ms | ${r.excursion} | " +
        "${"%.2f".format(r.lateChange * 100)}% | ${r.returnMismatch?.let { "%.2f".format(it * 100) + "%" } ?: "–"} |")
}
