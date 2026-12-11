package wordperch.ui.catalog

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.LocalSafeInsets
import wordperch.ui.screens.WordPerchApp
import wordperch.ui.tokens.Device
import java.io.File

/** A device frame the Playground shows a screen in, at the prototype's point sizes. */
private class Frame(val label: String, val device: Device, val width: Int, val height: Int, val insets: WindowInsets)

private val frames = listOf(
    Frame("Phone", Device.PHONE, 402, 874, WindowInsets(top = 54.dp, bottom = 34.dp)),
    Frame("Phone, landscape", Device.PHONE, 874, 402, WindowInsets(left = 54.dp, right = 54.dp, bottom = 21.dp)),
    Frame("Tablet", Device.TABLET, 1194, 834, WindowInsets(top = 32.dp, bottom = 20.dp)),
    Frame("TV", Device.TV, 1920, 1080, WindowInsets(0, 0, 0, 0)),
    Frame("Web", Device.WEB, 1440, 900, WindowInsets(0, 0, 0, 0)),
)

/** A screen to open, as the developer tour the apps take (`wp.tour`), against the sample library's Dune (id 75). */
private class Place(val label: String, val go: (AppModel) -> Unit)

private val places = listOf(
    Place("Focus") { it.tour = "reader:75:focus" },
    Place("Listen") { it.tour = "reader:75:listen" },
    Place("Page") { it.tour = "reader:75" },
    Place("Page, controls") { it.tour = "reader:75:controls" },
    Place("Page, display") { it.tour = "reader:75:type" },
    Place("Page, contents") { it.tour = "reader:75:contents" },
    Place("Chapter end") { it.tour = "debrief:75:4" },
    Place("Book finished") { it.tour = "finished" },
    Place("Home") { },
    Place("Library") { it.tab("library") },
    Place("Book") { it.tour = "book:75" },
    Place("Search") { it.tour = "search:dune" },
    Place("Notebook") { it.tab("notebook") },
    Place("Settings") { it.tab("settings") },
)

/**
 * The Playground: one window, a device frame and a screen picked on the left, the real app inside against the
 * sample library. Run with live reload, so every saved edit to the kit or the screens shows within a second:
 *   ./gradlew :ui:catalog:hotRunDesktop --auto
 */
fun main() = application {
    val fixture = remember {
        // Run from the repository or from this module's folder (as Gradle's run tasks do).
        val file = System.getProperty("wp.fixture")?.let(::File)
            ?: listOf("design/fixtures/sample.json", "../../design/fixtures/sample.json").map(::File).first { it.exists() }
        Fixture.load(file)
    }
    val covers = remember { System.getProperty("wp.covers")?.let(::File)?.takeIf { it.isDirectory } }
    Window(onCloseRequest = ::exitApplication, title = "WordPerch Playground",
        state = rememberWindowState(size = DpSize(1500.dp, 940.dp))) {
        var frame by remember { mutableStateOf(frames[0]) }
        var place by remember { mutableStateOf(places[0]) }
        var restarts by remember { mutableStateOf(0) }
        // The picks can also come from a file, so a session driving the Playground can switch it: lines of
        // "device=TV" and "screen=Focus" in ui/catalog/build/playground.go (or -Dwp.go). Each change applies once.
        androidx.compose.runtime.LaunchedEffect(Unit) {
            val go = File(System.getProperty("wp.go") ?: listOf("ui/catalog/build/playground.go", "build/playground.go").first { File(it).parentFile?.isDirectory == true })
            var seen = 0L
            while (true) {
                if (go.exists() && go.lastModified() != seen) {
                    seen = go.lastModified()
                    val want = go.readLines().mapNotNull { l -> l.split('=', limit = 2).takeIf { it.size == 2 }?.let { it[0].trim() to it[1].trim() } }.toMap()
                    want["device"]?.let { d -> frames.firstOrNull { it.label.equals(d, true) }?.let { frame = it } }
                    want["screen"]?.let { d -> places.firstOrNull { it.label.equals(d, true) }?.let { place = it } }
                    restarts++
                }
                kotlinx.coroutines.delay(400)
            }
        }
        Row(Modifier.fillMaxSize().background(Color(0xFF0B0B0D))) {
            Column(Modifier.width(210.dp).fillMaxHeight().background(Color(0xFF141417)).verticalScroll(rememberScrollState()).padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Label("DEVICE")
                frames.forEach { f -> Pick(f.label, f == frame) { frame = f } }
                Label("SCREEN")
                places.forEach { p -> Pick(p.label, p == place) { place = p } }
                Label("")
                Pick("Restart screen", false) { restarts++ }
            }
            BoxWithConstraints(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                val scale = minOf(maxWidth.value / frame.width, maxHeight.value / frame.height, 1f)
                Box(Modifier.size((frame.width * scale).dp, (frame.height * scale).dp).clip(RoundedCornerShape((if (frame.device == Device.PHONE) 34 else 10).dp * scale))) {
                    val outer = LocalDensity.current
                    CompositionLocalProvider(LocalDensity provides Density(outer.density * scale, outer.fontScale)) {
                        Box(Modifier.size(frame.width.dp, frame.height.dp)) {
                            key(frame, place, restarts) { Screen(fixture, covers, frame, place) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Screen(fixture: Fixture, covers: File?, frame: Frame, place: Place) {
    val scope = rememberCoroutineScope()
    val model = remember {
        val server = FakeServer(fixture, covers, ServerState.ANSWERS, true)
        AppModel(FakePlatform(frame.device, server), scope).also(place.go)
    }
    CompositionLocalProvider(LocalSafeInsets provides frame.insets) { WordPerchApp(model) }
}

@Composable
private fun Label(text: String) =
    BasicText(text, Modifier.padding(top = 14.dp, bottom = 4.dp), style = TextStyle(Color(0xFF8A8A92), 11.sp, FontWeight.SemiBold, letterSpacing = 1.sp))

@Composable
private fun Pick(text: String, on: Boolean, onClick: () -> Unit) =
    BasicText(text, Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).background(if (on) Color(0xFF2A2A30) else Color.Transparent)
        .clickable(onClick = onClick).padding(horizontal = 10.dp, vertical = 7.dp),
        style = TextStyle(if (on) Color.White else Color(0xFFC8C8CE), 14.sp, if (on) FontWeight.SemiBold else FontWeight.Normal))
