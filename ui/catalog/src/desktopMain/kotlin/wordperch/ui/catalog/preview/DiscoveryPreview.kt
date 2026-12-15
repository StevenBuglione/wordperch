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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode

@OptIn(ExperimentalResourceApi::class)
private fun fixtureImage(file: String) = checkNotNull(Conversation::class.java.getResourceAsStream("/" + file))
    .use { it.readBytes() }.decodeToImageBitmap()

private val homeMargin @Composable get() = gutter + view.side.dp
internal val harbour by lazy { fixtureImage("harbour.jpg") }
private val albums by lazy { fixtureImage("audio-review.jpg") }
private val names = listOf("Salt & Stars","Flight Path","A Quiet North","Deep Cuts","After Hours","Orbit")
private val bylines = listOf("Read by Etta Bell","Read by Lena Moss","Read by James Holt","Culture   ·   32 min","Stories   ·   46 min","Science   ·   24 min")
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

@Composable
private fun ShelfTitle(text: String, action: String? = null, more: () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(horizontal = homeMargin, vertical = if (wp.isTv) 12.dp else 5.dp),
        verticalAlignment = Alignment.CenterVertically) {
        WpText(text, if (wp.isTv) 37f else if (topTabs) 26f else 21f, ink, Modifier.weight(1f), FontWeight.SemiBold)
        if (action != null) WpText(action,meta,gold,Modifier.action(action,click=more).padding(10.dp))
    }
}

@Composable
private fun Printed(c: Conversation, ids: List<Int>, up: FocusRequester? = null) {
    val w = when { wp.isTv -> 202; view.wide -> 165; view.split -> 144; else -> 112 }
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal=homeMargin,vertical=gap*.54f),
        horizontalArrangement=Arrangement.spacedBy(gap*.83f)) {
        ids.forEach { id ->
            val controls = if (up == null) Modifier else Modifier.focusProperties { this.up = up }
            Jacket(id,w,controls.action(titles[id],RoundedCornerShape(10.dp)) { c.journey.book=id; c.visit(DETAIL) })
        }
    }
}

@Composable
private fun AudioShelf(c: Conversation, podcast: Boolean, first: Boolean = false) {
    val width = when { wp.isTv -> 222; view.wide -> ((view.w-342)/6).coerceAtMost(218); topTabs -> 166; else -> 142 }
    val pick = if (podcast) 3..5 else 0..2
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal=homeMargin,vertical=gap*.52f),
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

@Composable
private fun Collections(c: Conversation, illustrated: Boolean) {
    val width = when { wp.isTv -> 538; view.wide -> (view.w-176)/3; topTabs -> 298; else -> 248 }
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal=homeMargin,vertical=gap*.56f),
        horizontalArrangement=Arrangement.spacedBy(gap)) {
        sets.forEachIndexed { i,title ->
            Box(Modifier.width(width.dp).aspectRatio(1.85f).action(title,shape) {
                c.journey.collection = i; c.visit(COLLECTION)
            }.clip(shape),Alignment.BottomStart) {
                if (!illustrated) Spacer(Modifier.fillMaxSize().background(tile))
                else if (i == 0) Image(panorama,null, Modifier.fillMaxSize(),contentScale = ContentScale.Crop)
                else Art(if (i==1) 4 else 3,Modifier.fillMaxSize())
                Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to Color.Transparent,1f to Color.Black.copy(.85f))))
                WpText(title,bodySize*1.23f,Color.White,Modifier.padding(gap),book=true)
            }
        }
    }
}

@Composable
private fun ContinueHero(c: Conversation, up: FocusRequester, primary: FocusRequester, art: Boolean) {
    val j = c.journey
    val tv = wp.isTv
    val height = when { tv -> 589; view.short -> 300; view.wide -> (view.h * .59f).toInt(); view.split -> 576; else -> 469 }
    val start = when { tv -> 98; view.short -> 20; view.wide -> 64; else -> 35 }
    Box(Modifier.fillMaxWidth().height(height.dp)) {
        if (art) {
            Banner(harbour,Modifier.fillMaxWidth().height(height.dp), when {
                view.wide || view.short -> BiasAlignment(0f,-.78f)
                view.split -> BiasAlignment(.36f,0f)
                else -> BiasAlignment(.71f,0f)
            })
            if (!view.wide && !view.short) Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(
                .33f to Color.Transparent, .72f to Color.Black.copy(.56f),1f to canvas)))
        } else Box(Modifier.align(Alignment.CenterEnd).padding(end=homeMargin,top=headerSpace)) {
            Jacket(0, when { tv -> 285; view.wide -> 202; view.short -> 118; else -> 94 })
        }
        Column(Modifier.align(Alignment.BottomStart).padding(start = homeMargin, end = homeMargin, bottom = start.dp)) {
            WpText("Continue reading",meta,gold,weight=FontWeight.SemiBold)
            WpText(BOOK, when { tv -> 104f; view.wide -> 78f; view.split -> 64f; view.short -> 42f; else -> 44f },
                ink,Modifier.padding(top=gap*.28f,bottom=gap*.4f),book=true,lineHeight=1.08f,letterSpacing=-1.4f)
            Row(verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(gap*.63f)) {
                Box(Modifier.width(if (tv) 114.dp else 65.dp).height(if (tv) 6.dp else 4.dp).background(Color.Gray.copy(.55f),pill)) {
                    Spacer(Modifier.fillMaxHeight().fillMaxWidth(.56f).background(gold,pill))
                }
                WpText("Chapter " + j.chapter + "   ·   12 min left",meta,ink)
            }
            Spacer(Modifier.height(gap*1.14f))
            Row(Modifier.focusProperties { this.up=up },horizontalArrangement=Arrangement.spacedBy(gap*.60f),
                verticalAlignment=Alignment.CenterVertically) {
                Box(Modifier.focusRequester(primary)) {
                    Action(WpIcons.bookOpen,"Resume", true) { j.book=0;c.visit(PAGE) }
                }
                Action(WpIcons.history, "Catch me up") { j.book=0;c.open(Topic.RECAP) }
                if (view.split) Action(WpIcons.headphones,"Listen") { j.book=0;c.visit(PLAYER) }
                if (view.wide) Action(WpIcons.users,"Explore") { c.study.show(StudyPage.ENCYCLOPEDIA) }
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
internal fun Discover(c: Conversation, illustrated: Boolean, shelves: Boolean) {
    val j = c.journey
    val tv = wp.isTv
    val header = remember { FocusRequester() }
    val primary = remember { FocusRequester() }
    val density = androidx.compose.ui.platform.LocalDensity.current.density
    val scroll = remember { ScrollState(if (shelves) 0 else (j.homeDepth*density).toInt()) }
    val art = illustrated && wp.mode == Mode.DARK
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
            Column(Modifier.fillMaxSize().padding(bottom = if (topTabs || view.short) 0.dp else view.bottom.dp+70.dp)
                .verticalScroll(scroll)) {
                if (!shelves) {
                    ContinueHero(c,header,primary,art)
                    ShelfTitle(if (variant) "Worlds after dark" else "Winter reading")
                    Printed(c,if (variant) listOf(5,6,4,2,0,1,3) else listOf(1,2,3,4,5,6,0),if (tv) primary else null)
                    Spacer(Modifier.height(gap))
                } else Spacer(Modifier.height(inset+headerSpace+gap))
                val paired = group == 0 && view.wide
                if (paired) Row(Modifier.fillMaxWidth()) {
                    Column(Modifier.weight(1f)) {
                        ShelfTitle("Audiobooks")
                        AudioShelf(c,false,shelves)
                    }
                    Column(Modifier.weight(1f)) {
                        ShelfTitle("New podcast episodes")
                        AudioShelf(c,true)
                    }
                } else if (group != 2) {
                    ShelfTitle("Audiobooks")
                    AudioShelf(c,false,shelves)
                }
                if (group != 2) Spacer(Modifier.height(gap))
                if (!j.enabled("Hide collections")) {
                    ShelfTitle("Curated collections")
                    Collections(c,illustrated)
                    Spacer(Modifier.height(gap))
                }
                ShelfTitle("Inside " + BOOK,"See all") { c.study.show(StudyPage.ENCYCLOPEDIA) }
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal=homeMargin,vertical=gap*.5f),
                    horizontalArrangement=Arrangement.spacedBy(gap)) {
                    people.forEachIndexed { i, person ->
                        Column(Modifier.action(person.name,shape) { c.study.show(StudyPage.BIO,i) },
                            horizontalAlignment = Alignment.CenterHorizontally) {
                            Box(Modifier.size(if (tv) 175.dp else if (view.split) 124.dp else 82.dp).clip(pill).background(tile),Alignment.Center) {
                                if (illustrated) Art(i,Modifier.fillMaxSize()) else WpText(person.name.take(1),titleSize,ink,book=true)
                            }
                            WpText(person.name,bodySize,ink,Modifier.padding(top=gap*.4f))
                        }
                    }
                }
                if (!paired && group != 1) {
                    Spacer(Modifier.height(gap))
                    ShelfTitle("New podcast episodes")
                    AudioShelf(c,true)
                }
                Spacer(Modifier.height(gap))
                ShelfTitle("Because you read " + BOOK)
                Printed(c,listOf(3,1,6,2,5,4))
                Column(Modifier.widthIn(max=pageWidth).padding(horizontal=homeMargin,vertical=gap),
                    verticalArrangement=Arrangement.spacedBy(10.dp)) {
                    Section("Pick up where you left off")
                    if (j.savedRecap) Item("Saved recap","Through Chapter 7",WpIcons.history) { c.previewRecap(saved=true) }
                    Item(c.study.quizLabel,BOOK,WpIcons.lightbulb) { c.open(Topic.QUIZ) }
                    c.to(DUE,"From your notebook",WpIcons.notebookPen)
                    c.to(TRAIN,"Flashcards, matching and more",WpIcons.star)
                    c.to(PERSONALIZE,"Choose what appears here",WpIcons.settings)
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
        if (!topTabs && !view.short) Box(Modifier.align(Alignment.BottomCenter).padding(horizontal = homeMargin)
            .padding(bottom=view.bottom.dp+6.dp)) { Dock(c,HOME) }
    }
}

@Composable
internal fun LibraryPage(c: Conversation, place: Place, illustrated: Boolean) {
    val j = c.journey
    if (place == DETAIL) {
        val id = j.book
        Shell(c,"Book details",j.title,authors[id],lead={
            Jacket(id,when { wp.isTv -> 250; view.short -> 94; view.wide -> 202; else -> 143 })
        }) {
            Action(WpIcons.bookOpen,if (id==0) "Resume" else "Preview",true) { c.visit(PAGE) }
            if (id==0) {
                Prose("At the last crossing before high tide, a mapmaker’s daughter must choose who can be trusted with a key.")
                Item("Explore the story","Characters, places and objects",WpIcons.users) { c.study.show(StudyPage.ENCYCLOPEDIA) }
                Item("Catch me up",icon=WpIcons.history) { c.open(Topic.RECAP) }
                c.to(PLAYER,icon=WpIcons.headphones,label="Listen")
                c.to(END,"Recap, characters and practice",WpIcons.sparkles,label="Study this book")
            }
            c.to(AUTHOR,"Author",WpIcons.userRound,label=authors[id])
            if (id < 2) c.to(SERIES,"Two books",WpIcons.library,label="The Harbour novels")
            c.to(COPIES,"Compare formats and reading position",WpIcons.bookOpen)
            c.to(LOAN,"Household",WpIcons.share)
            c.to(SEND, icon=WpIcons.smartphone)
        }
        return
    }
    Column(Modifier.fillMaxSize().then(view.safe)) {
        Box(Modifier.padding(horizontal=gutter)) { AppHeader(c, LIBRARY) }
        val shelf = j.pick("library")
        Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()).padding(vertical=gap),
            verticalArrangement=Arrangement.spacedBy(gap*.7f)) {
            WpText("Library",titleSize,ink,Modifier.padding(horizontal=gutter),book=true)
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal=gutter,vertical=8.dp),
                horizontalArrangement=Arrangement.spacedBy(gap*.6f)) {
                listOf("Books","Audiobooks","Podcasts").forEachIndexed { i,kind ->
                    WpText(kind,meta,if (shelf==i) canvas else ink,Modifier.action(kind,initial=i==0) {
                        j.choose("library",i)
                    }.background(if (shelf==i) ink else tile,pill).padding(horizontal=gap*.76f,vertical=gap*.72f))
                }
            }
            key(shelf) {
                if (shelf==0) BookRowInset(c) else AudioShelf(c,shelf==2)
            }
            Column(Modifier.widthIn(max=pageWidth).padding(horizontal=gutter),verticalArrangement=Arrangement.spacedBy(9.dp)) {
                if (shelf==0) {
                    Row(Modifier.fillMaxWidth().action("Book explorer",shape) { c.study.show(StudyPage.ENCYCLOPEDIA) }
                        .background(tile,shape).clip(shape),verticalAlignment=Alignment.CenterVertically) {
                        if (illustrated) Art(0,Modifier.size(if (wp.isTv) 136.dp else 88.dp))
                        Column(Modifier.weight(1f).padding(gap*.7f)) {
                            WpText("Book explorer",meta,gold)
                            WpText(BOOK,bodySize*1.24f,ink,book=true)
                        }
                        WpIconView(WpIcons.chevronRight,meta+2,ink,Modifier.padding(end=gap))
                    }
                    c.to(SERIES,"2 books by Mae Linden",WpIcons.library,label="The Harbour novels")
                    c.to(SCAN,"Look up a book",WpIcons.scanText)
                }
                c.to(SOURCES,"Manage libraries",WpIcons.server)
                c.to(INBOX,"Review an import",WpIcons.download)
            }
        }
        if (!topTabs && !view.short) Box(Modifier.align(Alignment.CenterHorizontally).padding(horizontal=gutter,vertical=6.dp)) { Dock(c,LIBRARY) }
    }
}

@Composable
private fun BookRowInset(c: Conversation) = Box(Modifier.padding(horizontal=gutter)) { BookRow(c,titles.indices.toList()) }

private val tracks = listOf(
    listOf("The lighthouse","Open water","Night crossing"),listOf("Departure","Into the wind","Touchdown"),
    listOf("Fresh snow","Tree line","The last thaw"),listOf("Hidden tracks","B sides","Second listen"),
    listOf("Midnight train","The night shift","Last orders"),listOf("First light","Signals","A pale blue dot")
)

@Composable
internal fun AudioDetail(c: Conversation) {
    val j = c.journey
    val id = j.volume
    val podcast = id >= 3
    val label = if (podcast) "Episode" else "Chapter"
    Shell(c,if (podcast) "Podcast" else "Audiobook",names[id],bylines[id],lead={
        Album(id, when { wp.isTv -> 416; view.short -> 124; view.split -> 268; else -> 198 })
    }) {
        Section(label+" "+(j.episode+1))
        WpText(tracks[id][j.episode],titleSize*.76f,ink,book=true)
        Spacer(Modifier.height(gap*.35f))
        Row(horizontalArrangement=Arrangement.spacedBy(gap*.55f)) {
            Action(if (j.listening) WpIcons.pause else WpIcons.play,if (j.listening) "Pause" else "Play",true) { j.listening=!j.listening }
            val saved = j.enabled("saved$id")
            Action(if (saved) WpIcons.circleCheck else WpIcons.star,
                if (podcast) (if (saved) "Following" else "Follow") else (if (saved) "Saved" else "Save")) { j.toggle("saved$id") }
        }
        Section(if (podcast) "Latest episodes" else "Chapters")
        tracks[id].forEachIndexed { i,track ->
            Item(track, label+" "+(i+1),WpIcons.headphones,checked=i==j.episode) { j.episode=i; j.listening=false }
        }
        val rates = listOf("1×","1.25×","1.5×","2×")
        Item("Playback speed",rates[j.pick("audioRate")]) { j.cycle("audioRate",rates.size) }
    }
}

@Composable
internal fun CollectionView(c: Conversation, place: Place) {
    val j = c.journey
    if (place == PERSONALIZE) {
        Shell(c,"Home","Your shelves","Keep reading progress in place as your recommendations change.",WpIcons.library) {
            Item("Next selection",if (j.enabled("New edition")) "Worlds after dark" else "Winter reading",WpIcons.sparkles,true) {
                j.toggle("New edition")
            }
            Item("Audio rows",listOf("Both","Audiobooks","Podcasts")[j.pick("mix")],WpIcons.headphones) { j.cycle("mix",3) }
            Item("Curated collections",checked=!j.enabled("Hide collections")) { j.toggle("Hide collections") }
            Action(WpIcons.house,"See Home") { j.homeDepth=0;c.visit(HOME) }
        }
    } else {
        val id=j.collection
        Shell(c,"Curated collection",sets[id],listOf("Stories for the hours after the last light goes out.",
            "Harbours, crossings and the people who wait on shore.","Three journeys into unfamiliar territory.")[id],
            lead={ Box(Modifier.fillMaxWidth().aspectRatio(2.2f).clip(shape)) {
                if (id==0) Image(panorama,null,Modifier.fillMaxSize(),contentScale=ContentScale.Crop)
                else Art(if (id==1) 4 else 3,Modifier.fillMaxSize())
            } }) {
            Section("In this collection")
            BookRow(c,series[id],true)
            j.switch("Save “"+sets[id]+"”")
            c.to(PERSONALIZE,"Change the rows on Home",WpIcons.settings)
        }
    }
}
