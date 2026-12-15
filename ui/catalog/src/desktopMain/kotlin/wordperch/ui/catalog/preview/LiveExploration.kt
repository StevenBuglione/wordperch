package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.input.pointer.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode

internal val ideaSplit @Composable get() = view.wide || view.short
internal val ideaEdge @Composable get() = if (wp.isTv) 48.dp else gutter
internal val accent @Composable get() = if (wp.mode == Mode.PAPER) Color(0xff146960) else Color(0xff96e1d1)

@Composable
internal fun Modifier.frost(round: Shape = pill) = clip(round)
    .background(Brush.linearGradient(listOf(ink.copy(.115f),ink.copy(.045f),ink.copy(.075f))))
    .border(1.dp,Brush.verticalGradient(listOf(ink.copy(.23f),ink.copy(.055f),ink.copy(.13f))),round)

@Composable
internal fun ChoicePill(text: String, first: Boolean = false, solid: Boolean = false, icon: WpIcon? = null, click: () -> Unit) {
    val color = if (solid) canvas else ink
    Row(Modifier.action(text,initial=first,click=click)
        .then(if (solid) Modifier.background(ink,pill) else Modifier.frost())
        .heightIn(min=if (wp.isTv) 68.dp else 46.dp)
        .padding(horizontal=if (wp.isTv) 30.dp else if (small) 14.dp else 21.dp,vertical=6.dp),
        verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(8.dp)) {
        if (icon != null) WpIconView(icon,meta+4,color)
        WpText(text,if (wp.isTv) 25f else if (small) 15f else 17f,color,weight=FontWeight.Medium)
    }
}

@Composable
internal fun LiveExploration(c: Conversation, art: Boolean) {
    val lab = c.lab
    val f = lab.frame
    val tv = wp.isTv
    val private = tv && lab.privatePage
    val motion = !wp.reduceMotion
    val model = lab.modelContext
    val tone by animateColorAsState(when {
        model -> Color(0xff315c72)
        f.page == FORK -> Color(0xff6b3862)
        f.page == KINSHIP -> Color(0xff8b5128)
        else -> Color(0xff18595b)
    },tween(if (motion) 580 else 0))
    val tint = canvas
    val paper = wp.mode == Mode.PAPER
    val side = ideaSplit
    val tray = lab.tray
    val version = lab.revision
    val familyView=f.page in listOf(IDEAS,KINSHIP,HANDSET,LIVEVOICE)
    val diagram = if (familyView) -1 else version
    CompositionLocalProvider(LocalTarget provides tv) {
        Box(Modifier.fillMaxSize().background(tint).pointerInput(lab) {
            awaitPointerEventScope {
                while (true) {
                    val event=awaitPointerEvent(PointerEventPass.Initial)
                    if (event.type==PointerEventType.Press || event.type==PointerEventType.Scroll) lab.touring=false
                }
            }
        }) {
            Canvas(Modifier.fillMaxSize()) {
                drawRect(Brush.radialGradient(listOf(tone.copy(if (paper) .12f else .74f),Color.Transparent),
                    center=androidx.compose.ui.geometry.Offset(size.width * (if (side) .76f else .58f),size.height*.38f),
                    radius=size.maxDimension*.53f))
            }
            Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=ideaEdge),
                horizontalAlignment=Alignment.CenterHorizontally) {
                IdeaHeader(c,private)
                if (private) {
                    Column(Modifier.weight(1f).widthIn(max=1060.dp),verticalArrangement=Arrangement.Center) {
                        Heading("Private workspace",if (lab.paired) "Continue on your phone" else "Keep this on your phone",
                            "Your draft, saved ideas and permission choices stay off the shared display.")
                        Spacer(Modifier.height(gap))
                        if (!lab.paired) ChoicePill("Use phone",true,true,WpIcons.smartphone) { lab.paired=true }
                        else ChoicePill("Return to discussion",true,true) { lab.back() }
                    }
                    return@Column
                }
                if (tray != null && tray != Tray.VOICE) {
                    Box(Modifier.weight(1f).fillMaxWidth(),Alignment.Center) { BrainTray(c,tray) }
                    return@Column
                }
                Box(Modifier.weight(1f).fillMaxWidth(),Alignment.Center) {
                    key(diagram) {
                        val reveal=remember { Animatable(if (motion) 0f else 1f) }
                        LaunchedEffect(Unit) { if (motion) reveal.animateTo(1f,tween(350)) }
                        val transform=Modifier.graphicsLayer {
                            alpha=reveal.value
                            translationY=(1f-reveal.value)*14.dp.toPx()
                        }
                        if (side) Row(Modifier.fillMaxWidth().then(transform),horizontalArrangement=Arrangement.spacedBy(
                            if (view.short) 24.dp else gap*2.1f),verticalAlignment=Alignment.CenterVertically) {
                            Column(Modifier.weight(if (view.short) 1f else .88f).verticalScroll(rememberScrollState())
                                .padding(vertical=if (view.short) 2.dp else gap*.45f)) {
                                key(version) {
                                    Answer(lab,f)
                                    if (tray!=Tray.VOICE) FollowUps(lab,f)
                                }
                            }
                            Column(Modifier.weight(if (view.short) 1f else 1.12f).verticalScroll(rememberScrollState())
                                .padding(vertical=if (view.short) 2.dp else gap*.55f)) {
                                IdeaVisual(lab,f,art)
                            }
                        } else Column(Modifier.widthIn(max=676.dp).fillMaxWidth().then(transform)
                            .verticalScroll(rememberScrollState()).padding(vertical=gap*.55f)) {
                            Title(f)
                            Spacer(Modifier.height(gap*.72f))
                            val explainFirst = f.page in listOf(RESEARCH,LESSON,NUDGE,DISCOVERIES,MANUSCRIPT)
                            if (explainFirst) {
                                Explanation(lab,f)
                                Spacer(Modifier.height(gap*.75f))
                            }
                            IdeaVisual(lab,f,art)
                            if (!explainFirst) {
                                Spacer(Modifier.height(gap*.75f))
                                Explanation(lab,f)
                            }
                            if (tray!=Tray.VOICE) key(version) { FollowUps(lab,f) }
                        }
                    }
                }
                if (lab.notice.isNotEmpty()) WpText(lab.notice,meta,accent,Modifier.padding(6.dp))
                if (tray == Tray.VOICE) VoiceDock(c) else DialogueBar(c)
            }
        }
    }
}

@Composable
private fun IdeaHeader(c: Conversation, private: Boolean) {
    val lab=c.lab
    val tv=wp.isTv
    val size=if (tv) 64 else 44
    Row(Modifier.fillMaxWidth().padding(vertical=if (view.short) 3.dp else 9.dp),
        verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(if (small) 6.dp else 13.dp)) {
        Button(WpIcons.chevronLeft,"Back",size=size,glyph=size/2) { lab.back() }
        Column(Modifier.weight(1f)) {
            WpText(when {
                private -> "Exploration"
                lab.modelContext -> "The Reader’s Club"
                else -> lab.origin
            }, if (tv) 31f else if (small) 17f else 20f,ink,weight=FontWeight.Medium)
            if (!view.short) WpText(if (lab.paired) "Phone connected" else "Live exploration",meta-1,wp.colors.text2)
        }
        if (tv && !private) ChoicePill(if (lab.paired) "Disconnect" else "Use phone",icon=WpIcons.smartphone) {
            lab.paired=!lab.paired
        }
        if (!private && lab.tray==null) {
            if (lab.page !in listOf(DISCOVERIES,NUDGE,RESEARCH)) Button(WpIcons.bookmark,"Save discovery",size=size,glyph=size/2) {
                lab.proposeSave()
            }
            Button(WpIcons.ellipsis,"Explore options",size=size,glyph=size/2) { lab.tray=Tray.MENU }
        }
        Button(WpIcons.x,"Close exploration",size=size,glyph=size/2) { lab.close() }
    }
}

@Composable
private fun Title(f: IdeaFrame) {
    val label = when (f.page) {
        FORK -> "Hypothesis   ·   Outside the story"
        RESEARCH -> "Outside sources   ·   Preview"
        FINDINGS -> "External source   ·   Fictional example"
        SIMULATE, CRITIQUE -> "Experiment   ·   Six months"
        MANUSCRIPT -> "Private   ·   Editable"
        DISCOVERIES -> "Your notebook"
        ANCHOR_IDEA -> "From your place"
        NUDGE -> "Suggestions"
        PROOF -> "Source   ·   Reading position held"
        SLIDES -> "Presentation   ·   "+(f.slide+1)+" of 3"
        LESSON -> "Practice   ·   One question"
        CONTRAST -> "Across your library"
        else -> "Interpretation   ·   Through Chapter 7"
    }
    if (f.question.isNotEmpty() && !view.short) {
        WpText("“"+f.question+"”",meta,wp.colors.text2,Modifier.padding(bottom=gap*.68f),italic=true)
    }
    WpText(label,meta,accent,weight=FontWeight.Medium)
    WpText(ideaTitle(f),when { wp.isTv -> 82f;view.wide -> 57f;view.short -> 30f;view.split -> 48f;else -> 35f },
        ink,Modifier.padding(top=gap*.26f),book=true,lineHeight=1.05f,letterSpacing=-.8f)
}

@Composable
private fun Explanation(lab: Brainstorm,f: IdeaFrame) {
    WpText(lab.response(f),when { wp.isTv -> 32f; view.short -> 16f; else -> bodySize },
        wp.colors.text2,lineHeight=if (view.short) 1.32f else 1.44f)
    if (f.page in listOf(IDEAS,HANDSET,LIVEVOICE,KINSHIP,FORK,FINDINGS,SIMULATE,CRITIQUE,UNAVAILABLE,ANCHOR_IDEA)) {
        val index=referenceFor(f)
        val title=sources.getOrNull(index)?.label ?: lab.origin
        Row(Modifier.padding(top=if (view.short) 1.dp else gap*.46f).action("Check source") { lab.go(PROOF,proof=index) }
            .heightIn(min=if (wp.isTv) 64.dp else 44.dp).padding(horizontal=4.dp),
            verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(8.dp)) {
            WpIconView(WpIcons.bookOpen,meta+3,gold)
            WpText(title,meta,gold,Modifier.weight(1f,fill=false))
            WpIconView(WpIcons.chevronRight,meta,gold)
        }
    }
}

@Composable
private fun Answer(lab: Brainstorm,f: IdeaFrame) {
    Title(f)
    Spacer(Modifier.height(if (view.short) 5.dp else gap*.65f))
    Explanation(lab,f)
}

@Composable
private fun FollowUps(lab: Brainstorm,f: IdeaFrame) {
    val steps=lab.nextSteps(f)
    if (steps.isEmpty()) return
    Spacer(Modifier.height(if (view.short) 1.dp else gap*.66f))
    Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical=if (view.short) 2.dp else 6.dp),horizontalArrangement=Arrangement.spacedBy(10.dp)) {
        steps.forEachIndexed { i,step ->
            ChoicePill(step.label,first=i==0,solid=i==0) {
                lab.go(step.page,step.question,family=step.label!="His choice")
            }
        }
    }
}

@Composable
private fun DialogueBar(c: Conversation) {
    val lab=c.lab
    val tv=wp.isTv
    val size=if (tv) 60 else 44
    val field=lab.input
    Row(Modifier.widthIn(max=if (tv) 1080.dp else 740.dp).fillMaxWidth()
        .padding(vertical=if (view.short) 4.dp else gap*.58f).frost().padding(6.dp),
        verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(6.dp)) {
        Button(WpIcons.plus,"Explore another idea",flat=true,size=size,glyph=size/2) { lab.tray=Tray.PROMPTS }
        if (tv) {
            WpText("Ask a follow-up",bodySize-3,wp.colors.text2,Modifier.weight(1f).action("Choose a question") {
                lab.tray=Tray.PROMPTS
            }.padding(vertical=10.dp))
        } else BasicTextField(field,Modifier.weight(1f).semantics { contentDescription="Ask a follow-up" }
            .onPreviewKeyEvent {
                if (it.type==KeyEventType.KeyDown && it.key==Key.Enter) { lab.ask(field.text.toString()); true } else false
            },lineLimits=TextFieldLineLimits.SingleLine,textStyle=TextStyle(ink,bodySize.sp,fontFamily=wp.ui),
            cursorBrush=SolidColor(gold),decorator={ inner -> Box {
                if (field.text.isEmpty()) WpText("Ask a follow-up",bodySize,dim)
                inner()
            } })
        if (field.text.isNotBlank() && !tv) Button(WpIcons.arrowUp,"Send",solid=true,size=size) { lab.ask(field.text.toString()) }
        else {
            if (view.split) Ribbon(c,Modifier.width(if (tv) 132.dp else 92.dp).height(40.dp))
            Button(WpIcons.audioLines,"Voice preview",solid=true,size=size,glyph=size/2) { lab.tray=Tray.VOICE }
        }
    }
}
