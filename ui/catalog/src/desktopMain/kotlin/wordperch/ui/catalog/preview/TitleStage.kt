package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode

private val summaries = listOf(
    "At the last crossing before high tide, a mapmaker’s daughter must decide who can be trusted with a key.",
    "When the lighthouse falls silent, a keeper returns to the island where her father disappeared.",
    "A family returns to its abandoned orchard for one final harvest. Each tree holds a different memory.",
    "From the pull of the Moon to the shape of a bay, discover how water sets the rhythm of life on shore.",
    "A botanist inherits a glasshouse and a collection of letters hidden in its walls.",
    "Two strangers on the last tram follow a trail of photographs through a rain-soaked city.",
    "A clock that stopped at midnight draws its maker into the secrets of an old neighbourhood."
)
private val audioSummaries = listOf(
    "A lighthouse keeper sets out across the bay with an old chart and one night to reach the other shore.",
    "A pilot retraces the route of a forgotten expedition through the mountains.",
    "In a remote cabin, a winter spent recording birdsong becomes an unexpected lesson in stillness.",
    "Musicians revisit the overlooked tracks that changed how they listen.",
    "Stories from people whose working day starts after the city goes to sleep.",
    "A field guide to the night sky, one discovery at a time."
)

/** Blur a small crop of the actual selected cover before enlarging it to fill the device. */
@Composable
internal fun CoverLight(id: Int, audio: Boolean) {
    val bitmap=when { audio -> albums; id==0 -> cover; else -> jackets }
    val single=!audio && id==0
    val i=if (audio) id else id-1
    val width=bitmap.width/(if (single) 1 else 3)
    val height=bitmap.height/(if (single) 1 else 2)
    val src=if (single) IntOffset.Zero else IntOffset(i%3*width,i/3*height)
    val base=canvas
    val dark=wp.mode==Mode.DARK
    Box(Modifier.fillMaxSize().clipToBounds().background(base),Alignment.Center) {
        Canvas(Modifier.fillMaxSize(.20f).graphicsLayer { scaleX=6.8f;scaleY=6.8f;alpha=if(dark) .66f else .24f }
            .blur(19.dp)) {
            drawImage(bitmap,src,IntSize(width,height),dstSize=IntSize(size.width.toInt(),size.height.toInt()),
                filterQuality=FilterQuality.Medium)
        }
        Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(
            0f to base.copy(.19f),.4f to base.copy(.18f),.76f to base.copy(.89f),1f to base)))
        Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(
            0f to base.copy(.42f),.44f to Color.Transparent,.56f to Color.Transparent,1f to base.copy(.42f))))
    }
}

@Composable
internal fun TitleStage(c: Conversation,audio: Boolean) {
    val j=c.journey
    val id=if (audio) j.volume else j.book
    val title=if (audio) names[id] else titles[id]
    val podcast=audio && id>=3
    val type=when { podcast -> "Podcast"; audio -> "Audiobook"; else -> "Book details" }
    val tv=wp.isTv
    val jacket=when {
        tv -> if (audio) 363 else 257
        view.short -> if (audio) 112 else 82
        view.split -> if (audio) 246 else 180
        else -> if (audio) 183 else 133
    }
    val motion = !wp.reduceMotion
    val expand=remember { Animatable(if (motion) .87f else 1f) }
    LaunchedEffect(Unit) { if (motion) expand.animateTo(1f,spring(.82f,260f)) }
    Box(Modifier.fillMaxSize()) {
        CoverLight(id,audio)
        Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=gutter),
            horizontalAlignment=Alignment.CenterHorizontally) {
            Top(c,type) {
                Button(WpIcons.house,"Home",size=if(tv) 64 else 44,glyph=if(tv) 32 else 21) { c.visit(HOME) }
            }
            Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState())
                .padding(top=if(view.short) 0.dp else gap*.35f,bottom=gap),horizontalAlignment=Alignment.CenterHorizontally) {
                Box(Modifier.semantics { contentDescription="Selected cover" }.graphicsLayer { scaleX=expand.value;scaleY=scaleX }) {
                    if (audio) Album(id,jacket) else Jacket(id,jacket)
                }
                WpText(title,if(tv) 65f else if(view.short) 28f else titleSize,ink,
                    Modifier.padding(top=gap*.75f),book=true,lineHeight=1.1f,align=TextAlign.Center)
                WpText(if (audio) bylines[id] else authors[id],bodySize,wp.colors.text2,
                    Modifier.padding(top=5.dp),align=TextAlign.Center)
                if (audio) WpText((if (podcast) "Episode " else "Chapter ")+(j.episode+1)+"   ·   "+tracks[id][j.episode],
                    meta,gold,Modifier.padding(top=6.dp))
                Spacer(Modifier.height(gap*.76f))
                Row(horizontalArrangement=Arrangement.spacedBy(if (small) 7.dp else gap*.6f),verticalAlignment=Alignment.CenterVertically) {
                    if (audio) {
                        ChoicePill(if (j.listening) "Pause" else "Play",true,true,if (j.listening) WpIcons.pause else WpIcons.play) {
                            j.listening=!j.listening
                        }
                        val saved=j.enabled("saved$id")
                        ChoicePill(if (podcast) (if (saved) "Following" else "Follow") else (if (saved) "Saved" else "Save"),
                            icon=if (saved) WpIcons.check else WpIcons.plus) { j.toggle("saved$id") }
                    } else {
                        ChoicePill(if(id==0) "Resume" else "Read",true,true,WpIcons.bookOpen) { c.visit(PAGE) }
                        ChoicePill("Listen",icon=WpIcons.headphones) { c.visit(PLAYER) }
                    }
                    Button(WpIcons.sparkles,"Brainstorm",size=if (tv) 68 else 46,glyph=if(tv) 30 else 21) { c.brainstorm() }
                }
                WpText(if (audio) audioSummaries[id] else summaries[id],bodySize,wp.colors.text2,
                    Modifier.widthIn(max=if(tv) 1170.dp else 730.dp).padding(vertical=gap*.86f),align=TextAlign.Center,lineHeight=1.4f)
                Column(Modifier.widthIn(max=if (tv) 1040.dp else 685.dp).fillMaxWidth(),
                    verticalArrangement=Arrangement.spacedBy(8.dp)) {
                    if (audio) {
                        Section(if (podcast) "Latest episodes" else "Chapters")
                        tracks[id].forEachIndexed { n,track ->
                            Item(track,(if (podcast) "Episode " else "Chapter ")+(n+1),WpIcons.headphones,checked=n==j.episode) {
                                j.episode=n
                                j.listening=false
                            }
                        }
                        val speeds=listOf("1×","1.25×","1.5×","2×")
                        Item("Playback speed",speeds[j.pick("audioRate")]) { j.cycle("audioRate",speeds.size) }
                    } else {
                        c.to(QUEUE,"Chapter "+j.chapter+"   ·   "+chapters[j.chapter-1],WpIcons.list)
                        Item("Brainstorm together","Explore a question about this book",WpIcons.sparkles) { c.brainstorm() }
                        if (id==0) {
                            Item("Explore the story","Characters, places and objects",WpIcons.users) { c.study.browse() }
                            Item("Catch me up",icon=WpIcons.history) { c.open(Topic.RECAP) }
                            c.to(END,"Recap, characters and practice",WpIcons.sparkles,label="Study this book")
                        }
                        c.to(AUTHOR,"Author",WpIcons.userRound,label=authors[id])
                        if (id<2) c.to(SERIES,"Two books",WpIcons.library,label="The Harbour novels")
                        c.to(BOOK_MENU,icon=WpIcons.ellipsis)
                        c.to(COPIES,"Compare formats and reading position",WpIcons.bookOpen)
                        c.to(LOAN,"Household",WpIcons.share)
                        c.to(SEND,icon=WpIcons.smartphone)
                    }
                }
            }
        }
    }
}
