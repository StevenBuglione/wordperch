package wordperch.ui.catalog.preview

import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import kotlinx.coroutines.launch
import wordperch.ui.tokens.Device
import androidx.compose.ui.unit.*
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*


@OptIn(ExperimentalResourceApi::class)
private fun fixtureImage(file: String) = fixtureBytes(file).decodeToImageBitmap()

private val homeMargin @Composable get() = gutter + view.side.dp
internal val albums by lazy { fixtureImage("audio-review.jpg") }
internal val names = listOf("Salt & Stars","Flight Path","A Quiet North","Deep Cuts","After Hours","Orbit")
internal val bylines = listOf("Read by Etta Bell","Read by Lena Moss","Read by James Holt","Culture   ·   32 min","Stories   ·   46 min","Science   ·   24 min")
private val sets = listOf("Into the night","By the water","Far from home")
private val series = listOf(listOf(5,6,0),listOf(0,3,1),listOf(1,4,2))

@Composable
internal fun Album(id: Int, size: Int) {
    val corner = RoundedCornerShape((size * .075f).dp)
    Canvas(Modifier.size(size.dp).shadow(7.dp,corner).clip(corner).border(1.dp,Color.White.copy(.13f),corner)) {
        val cell = albums.width / 3
        drawImage(albums, IntOffset((id % 3) * cell+2,(id/3)*cell+2),IntSize(cell-4,cell-4),
            dstSize = IntSize(this.size.width.toInt(),this.size.height.toInt()),filterQuality=FilterQuality.Medium)
    }
}

@Composable
internal fun Banner(image: ImageBitmap, modifier: Modifier, align: Alignment = Alignment.Center) {
    Box(modifier) {
        Image(image, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, alignment = align)
        val bg = canvas
        Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(0f to bg.copy(.72f), .42f to bg.copy(.25f), .7f to Color.Transparent)))
        Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to bg.copy(.5f),
            .27f to Color.Transparent, .50f to Color.Transparent, .8f to bg.copy(.4f), 1f to bg)))
    }
}

/** Move by whole covers. The same scroll state also handles touch, trackpad and keyboard. */
@Composable
internal fun ShelfArrows(title: String, scroll: ScrollState, stride: Dp, inset: Dp) {
    if (view.device != Device.WEB || scroll.maxValue == Int.MAX_VALUE || scroll.maxValue == 0) return
    val scope = rememberCoroutineScope()
    val still = wp.reduceMotion
    val density = LocalDensity.current
    val step = with(density) { stride.roundToPx() }
    val available = scroll.viewportSize - with(density) { (inset * 2).roundToPx() }
    val page = (available / step).coerceAtLeast(1) * step
    @Composable fun arrow(right: Boolean) {
        val enabled = if (right) scroll.canScrollForward else scroll.canScrollBackward
        val label = if (right) "Scroll $title right" else "Scroll $title left"
        val control = if (enabled) Modifier.action(label) {
            val target = (scroll.value + if (right) page else -page).coerceIn(0, scroll.maxValue)
            scope.launch {
                if (still) scroll.scrollTo(target)
                else scroll.animateScrollTo(target, androidx.compose.animation.core.tween(330))
            }
        } else Modifier.semantics { contentDescription = label; role = Role.Button; disabled() }.alpha(.36f)
        Box(Modifier.size(44.dp).then(control), Alignment.Center) {
            Box(Modifier.size(36.dp).glass(), Alignment.Center) {
                WpIconView(if (right) WpIcons.chevronRight else WpIcons.chevronLeft, 19f, ink)
            }
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
        arrow(false)
        arrow(true)
    }
}

@Composable
private fun ShelfTitle(text: String, action: String? = null, more: () -> Unit = {}, controls: @Composable () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(horizontal = homeMargin, vertical = 5.dp).heightIn(min = if (wp.isTv) 68.dp else 44.dp),
        verticalAlignment = Alignment.CenterVertically) {
        WpText(text, if (wp.isTv) 37f else if (topTabs) 26f else 21f, ink, Modifier.weight(1f), FontWeight.SemiBold)
        if (action != null) Box(Modifier.heightIn(min = if (wp.isTv) 68.dp else 44.dp)
            .action(action, click = more).padding(horizontal = 8.dp), Alignment.Center) { WpText(action, meta, gold) }
        controls()
    }
}

@Composable
private fun Printed(c: Conversation, title: String, ids: List<Int>, up: FocusRequester? = null,
                    first: FocusRequester? = null, action: String? = null, more: () -> Unit = {}) {
    if (ids.isEmpty()) return
    val w = when { wp.isTv -> 178; view.wide -> if (view.h > 850) 161 else 137; view.split -> 144; else -> 112 }
    val spacing = gap * .83f
    val scroll = c.journey.shelfScroll(title)
    ShelfTitle(title, action, more) { ShelfArrows(title, scroll, w.dp + spacing, homeMargin) }
    Row(Modifier.fillMaxWidth().horizontalScroll(scroll).padding(horizontal = homeMargin, vertical = gap * .54f),
        horizontalArrangement = Arrangement.spacedBy(spacing)) {
        ids.forEach { id ->
            val controls = Modifier
                .then(if (up == null) Modifier else Modifier.focusProperties { this.up = up })
                .then(if (first != null && id == ids.first()) Modifier.focusRequester(first) else Modifier)
            Jacket(id, w, controls.action(titles[id], RoundedCornerShape(10.dp)) { c.journey.book = id; c.visit(DETAIL) })
        }
    }
}

@Composable
private fun OtherBooks(c: Conversation, variant: Boolean, primary: FocusRequester, first: FocusRequester) {
    val j = c.journey
    val others = j.alsoReading
    val unread = recentBooks.filterNot(j::started)
    val available = unread.filterNot { j.enabled("savedBook$it") }
    val themed = if (variant) listOf(5, 6, 4, 2, 0, 1, 3).filter { it in available } else emptyList()
    val saved = unread.filter { j.enabled("savedBook$it") }
    val recent = if (themed.isNotEmpty()) "Worlds after dark" else "Recently added"
    // The first nonempty shelf owns the D-pad path back to Resume. Each shelf gets its own row.
    val top = when { others.isNotEmpty() -> "Continue Reading"; available.isNotEmpty() -> recent; else -> "Saved" }
    @Composable fun books(title: String, ids: List<Int>, action: String? = null, more: () -> Unit = {}) {
        Printed(c, title, ids, primary.takeIf { top == title }, first.takeIf { top == title }, action, more)
    }
    books("Continue Reading", others)
    books(recent, themed.ifEmpty { available }, "See all") { j.tab(LIBRARY) }
    books("Saved", saved)
}

@Composable
private fun AudioShelf(c: Conversation, podcast: Boolean, first: Boolean = false) {
    val width = when { wp.isTv -> 222; view.wide -> ((view.w-342)/6).coerceAtMost(218); topTabs -> 166; else -> 142 }
    val pick = if (podcast) 3..5 else 0..2
    val title = if (podcast) "New podcast episodes" else "Audiobooks"
    val scroll = c.journey.shelfScroll(title)
    ShelfTitle(title) { ShelfArrows(title, scroll, width.dp + gap, homeMargin) }
    Row(Modifier.fillMaxWidth().horizontalScroll(scroll).padding(horizontal=homeMargin,vertical=gap*.52f),
        horizontalArrangement=Arrangement.spacedBy(gap)) {
        pick.forEach { id ->
            Column(Modifier.width(width.dp).action(names[id],RoundedCornerShape(16.dp),initial=first && id==pick.first) {
                c.journey.volume = id
                c.journey.episode = 0
                c.visit(if (podcast) PODCAST else AUDIO)
            }) {
                Album(id,width)
                WpText(names[id], bodySize,ink,Modifier.padding(top=gap*.5f),FontWeight.Medium)
                WpText(if (wp.isTv) bylines[id].removePrefix("Read by ").substringAfter("·   ") else bylines[id],meta-1,dim)
            }
        }
    }
}

/** Bring focused rows below the pinned tabs, even when travelling back up with a remote. */
@OptIn(ExperimentalFoundationApi::class)
private class ShelfInsets(val top: Float, val bottom: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float = when {
        offset < top -> offset - top
        offset + size > containerSize - bottom -> offset + size - containerSize + bottom
        else -> 0f
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun Discover(c: Conversation, shelves: Boolean) {
    val j = c.journey
    val tv = wp.isTv
    val last = j.lastRead
    if (!shelves && last == null) return LibraryPage(c, firstVisit = true)
    val below = remember { FocusRequester() }
    val header = remember { FocusRequester() }
    val primary = remember { FocusRequester() }
    val density = androidx.compose.ui.platform.LocalDensity.current.density
    val scroll = remember { ScrollState(if (shelves) 0 else (j.homeDepth*density).toInt()) }
    val reset = j.pick("homeReset")
    val first = remember { reset }
    val still = wp.reduceMotion
    LaunchedEffect(reset) {
        if (reset != first) {
            if (still) scroll.scrollTo(0) else scroll.animateScrollTo(0)
            if (tv && !shelves) primary.requestFocus()
        }
    }
    DisposableEffect(scroll) { onDispose { if (!shelves) j.homeDepth = (scroll.value/density).toInt() } }
    val variant = j.enabled("New edition")
    val inset = view.top.dp
    val group = j.pick("mix")
    val top = (inset+headerSpace+gap).value*density
    val spec = remember(top,density) { ShelfInsets(top,if (tv) 80f*density else 12f*density) }
    Box(Modifier.fillMaxSize()) {
        CompositionLocalProvider(LocalBringIntoViewSpec provides spec) {
            Column(Modifier.fillMaxSize().padding(bottom = if (topTabs) 0.dp else view.bottom.dp+56.dp)
                .verticalScroll(scroll)) {
                if (!shelves) {
                    CoverHero(c, checkNotNull(last), header, primary, below)
                    OtherBooks(c, variant, primary, below)
                } else {
                    Spacer(Modifier.height(inset+headerSpace+gap))
                    Printed(c, "Your books", recentBooks)
                }
                if (shelves || j.enabled("Show audio")) {
                    if (group != 2) {
                        AudioShelf(c, false, shelves)
                    }
                    if (group != 1) {
                        AudioShelf(c, true, shelves && group == 2)
                    }
                }
                if (shelves || j.enabled("Show collections")) {
                    sets.forEachIndexed { id, set ->
                        Printed(c, set, series[id], action = "Open collection") { j.collection = id; c.visit(COLLECTION) }
                    }
                }
                if (c.lab.saved.isNotEmpty() || j.savedRecap) {
                    ShelfTitle("From your notebook")
                    if (c.lab.saved.isNotEmpty()) ShelfLink("Discoveries", WpIcons.bookmark) { c.brainstorm(DISCOVERIES) }
                    if (j.savedRecap) ShelfLink("Saved recap", WpIcons.history) { c.previewRecap(saved = true) }
                }
                Box(Modifier.fillMaxWidth().padding(vertical=gap), Alignment.Center) {
                    ShelfLink("Edit Home", WpIcons.settings) { c.visit(PERSONALIZE) }
                }
                Spacer(Modifier.height(view.bottom.dp+gap))
            }
        }
        val raised by remember(density) { derivedStateOf { scroll.value > 84*density } }
        val shade by androidx.compose.animation.core.animateFloatAsState(if (raised) 1f else 0f,
            androidx.compose.animation.core.tween(if (still) 0 else 170))
        if (shade > 0f) Box(Modifier.fillMaxWidth().height(inset+headerSpace+20.dp).alpha(shade)
            .background(Brush.verticalGradient(.86f to canvas.copy(.97f),1f to Color.Transparent)))
        Box(Modifier.padding(horizontal=homeMargin).padding(top=inset)) {
            AppHeader(c, if (shelves) MIX else HOME,header, if (tv && !shelves) primary else null)
        }
        if (!topTabs) Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth()
            .background(Brush.verticalGradient(0f to Color.Transparent, .3f to canvas))
            .padding(top = 18.dp, bottom = view.bottom.dp)) { PhoneTabs(c, HOME) }
    }
}

internal val tracks = listOf(
    listOf("The lighthouse","Open water","Night crossing"),listOf("Departure","Into the wind","Touchdown"),
    listOf("Fresh snow","Tree line","The last thaw"),listOf("Hidden tracks","B sides","Second listen"),
    listOf("Midnight train","The night shift","Last orders"),listOf("First light","Signals","A pale blue dot")
)

@Composable
internal fun CollectionView(c: Conversation, place: Place) {
    val j = c.journey
    if (place == PERSONALIZE) {
        Shell(c,"Home","Your shelves","Keep reading progress in place as your recommendations change.",WpIcons.library) {
            Item("Next selection",if (j.enabled("New edition")) "Worlds after dark" else "Recently added",WpIcons.sparkles,true) {
                j.toggle("New edition")
            }
            j.switch("Show audio", "Include sample audiobooks and podcasts")
            if (j.enabled("Show audio")) Item("Audio rows",listOf("Both","Audiobooks","Podcasts")[j.pick("mix")],WpIcons.headphones) { j.cycle("mix",3) }
            Item("Curated collections",checked=j.enabled("Show collections")) { j.toggle("Show collections") }
            Action(WpIcons.house,"See Home") { j.homeDepth=0;c.visit(HOME) }
        }
    } else {
        val id=j.collection
        Shell(c,"Curated collection",sets[id],listOf("Stories for the hours after the last light goes out.",
            "Harbours, crossings and the people who wait on shore.","Three journeys into unfamiliar territory.")[id],
            lead = { BookRow(c,series[id],true) }) {
            j.switch("Save “"+sets[id]+"”")
            c.to(PERSONALIZE,"Change the rows on Home",WpIcons.settings)
        }
    }
}
