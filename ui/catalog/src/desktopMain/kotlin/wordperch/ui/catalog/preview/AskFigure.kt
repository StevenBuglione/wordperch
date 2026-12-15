package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import wordperch.ui.catalog.preview.AskTurn.*

/** A selected character, event or answer belongs to the thread, even across rotation. */
@Composable
internal fun AskFigure(c: Conversation, modifier: Modifier, inline: Boolean = false) {
    val tv = wp.isTv
    val tight = view.short || view.h <= 650
    val thread = c.askThread
    val type = c.askTurn
    val accent = gold
    val heading = if (tv) 45f else if (view.split) 30f else 22f
    val body = if (tv) 30f else if (view.split) 18f else 16f
    val gap = if (tv) 31.dp else if (tight) 10.dp else 18.dp
    val block = when (type) {
        DISCOVER -> "Sources"
        BOND -> "Connections"
        TIME -> "A timeline of trust"
        WHAT_IF -> "Two paths"
        COMPARE -> "Side by side"
        GUIDE -> "Study guide"
        QUIZ -> "Your answer"
        else -> return
    }
    Column(modifier.then(if (inline) Modifier else Modifier.verticalScroll(rememberScrollState())),
        verticalArrangement=Arrangement.Center) {
        if ((!inline || view.portraitTablet) && !view.short) {
            WpText(block,heading,ink,book=true)
            Spacer(Modifier.height(gap))
        }
        when(type) {
            DISCOVER -> {
                val ids = thread.latest.books.matches
                val shelf = inline && !view.portraitTablet || view.short
                if (shelf) {
                    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        for ((i, id) in ids.withIndex()) {
                            val selected = thread.event == i
                            Box(Modifier.action("Source " + titles[id], shape) { thread.event = i }
                                .border(2.dp, if (selected) gold else Color.Transparent, shape).padding(8.dp)) {
                                Jacket(id, if (view.short) 33 else 44)
                            }
                        }
                    }
                } else {
                    for ((i, id) in ids.withIndex()) {
                        val active = thread.event == i
                        Row(Modifier.fillMaxWidth().action("Source " + titles[id], shape) { thread.event = i }
                            .padding(vertical = if (tv) 15.dp else 8.dp, horizontal = 6.dp),
                            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
                            Jacket(id, if (tv) 64 else 40)
                            Column(Modifier.weight(1f)) {
                                WpText(titles[id], body, if (active) gold else ink)
                                WpText(c.journey.limit(id), if (tv) 24f else 14f, wp.colors.text2)
                            }
                            WpIconView(if (active) WpIcons.check else WpIcons.chevronRight, if (tv) 28f else 16f, dim)
                        }
                    }
                }
                ids.getOrNull(thread.event)?.let { id ->
                    val read = c.journey.started(id) || c.journey.finished(id)
                    WpText(if (shelf) titles[id] + "  ·  " + c.journey.limit(id)
                        else if (read) "From the text" else "From the description",
                        if (tv) 22f else 14f, gold, Modifier.padding(start = 6.dp, top = 9.dp))
                    WpText(if (read) "“" + sampleBooks[id].excerpt + "”" else sampleBooks[id].summary,
                        if (tv) 32f else if (shelf) 17f else 20f, ink,
                        Modifier.padding(horizontal = 6.dp, vertical = 8.dp), book = true, lineHeight = 1.32f)
                    if (ids.size > 1) {
                        if (tv) TvButton(WpIcons.minus, "Exclude this book") { c.excludeSource(id) }
                        else Link(WpIcons.minus, "Exclude this book", false) { c.excludeSource(id) }
                    }
                }
            }
            BOND -> {
                val place = thread.event
                val progress by animateFloatAsState(place / 2f,tween(if (wp.reduceMotion) 0 else 350))
                val nodes = listOf("Elin","Mara","Jory")
                val roles = listOf("Mother", "Daughter", "Gatekeeper")
                val icons = listOf(WpIcons.bookOpen, WpIcons.mapPin, WpIcons.lock)
                val diameter = if (tv) 129.dp else if (view.portraitTablet) 94.dp else if (view.split && !tight) 80.dp else 54.dp
                val edge = ink.copy(.24f)
                Box(Modifier.fillMaxWidth()) {
                    Canvas(Modifier.fillMaxWidth().height(diameter)) {
                        val y = size.height / 2
                        val step = size.width / 3
                        drawLine(edge,Offset(step/2,y),Offset(size.width-step/2,y), 1.5.dp.toPx())
                        val x = step/2 + step*2*progress
                        drawCircle(Brush.radialGradient(listOf(accent.copy(.23f),Color.Transparent),Offset(x,y),size.height),
                            size.height,Offset(x,y))
                        for (i in 1..2) drawCircle(accent, 3.dp.toPx(),Offset(step*i,y))
                    }
                    Row(Modifier.fillMaxWidth()) {
                        nodes.forEachIndexed { index, name ->
                            Column(Modifier.weight(1f).action(name,shape) { thread.event = index },
                                horizontalAlignment=Alignment.CenterHorizontally) {
                                Box(Modifier.size(diameter).background(sheet,pill)
                                    .border(if (place == index) 2.dp else 1.dp, if(place == index) accent else edge, pill),
                                    Alignment.Center) {
                                    WpIconView(icons[index], if (tv) 52f else 27f,if(place == index) accent else ink)
                                }
                                WpText(name,heading,ink,Modifier.padding(top=9.dp), book=true)
                                WpText(roles[index], if (tv) 25f else 13f,wp.colors.text2)
                            }
                        }
                    }
                }
                Spacer(Modifier.height(gap))
                WpText(listOf("Elin teaches Mara to read the tide lines.", "Mara gives Jory the key after the bell.",
                    "Jory stays when his watch is over.")[place],body,ink,Modifier.fillMaxWidth(),align=TextAlign.Center)
                if (!view.short) {
                    Spacer(Modifier.height(gap))
                    Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                    Spacer(Modifier.height(gap))
                    val quotation = listOf("One hour for each line.", "She drew the key from her pocket and held it out to him.",
                        "He had stayed long past his watch, though no one had asked him to.")[place]
                    WpText("“$quotation”", if (tv) 38f else if (inline) 19f else 24f, ink, Modifier.fillMaxWidth(), book = true,
                        italic = true, align = TextAlign.Center, lineHeight = 1.33f)
                }
                if ((!inline || view.portraitTablet) && !tv && !view.short) {
                    Spacer(Modifier.height(gap))
                    Link(WpIcons.bookOpen,if(place == 0) "Chapter 2" else "Chapter 6") {
                        c.topic = if(place == 0) Topic.MAP else Topic.KEY
                        c.panel=Panel.SOURCE
                    }
                }
            }
            TIME, WHAT_IF -> {
                listOf(RETURN,WATCH,HAND).forEachIndexed { i, beat ->
                    val selected = i == thread.event
                    val branch = type == WHAT_IF && i == 2
                    val title = if (branch) "The key stays with Mara" else beat.title
                    Row(Modifier.fillMaxWidth().action(title,shape) { thread.event = i }
                        .padding(vertical=if(tv) 19.dp else 10.dp),verticalAlignment=Alignment.CenterVertically,
                        horizontalArrangement=Arrangement.spacedBy(if(tv) 24.dp else 14.dp)) {
                        Canvas(Modifier.size(if(tv) 32.dp else 18.dp)) {
                            drawCircle(if(selected || branch) accent else accent.copy(.36f),style=Stroke(1.5.dp.toPx()))
                            if(selected) drawCircle(accent,size.width*.28f)
                        }
                        Column(Modifier.weight(1f)) {
                            WpText(if (branch) "Hypothetical" else listOf("Chapter 2","Chapter 6","Chapter 7")[i],
                                if(tv) 25f else 14f, if(selected) gold else dim)
                            WpText(title,if(tv) 39f else 22f,ink,book=true)
                            if (selected) WpText(if (branch) "Mara misses the crossing. What might she do next?"
                                else "“" + moments[i].passage + "”", body, if (branch) gold else wp.colors.text2,
                                Modifier.padding(top = 8.dp), book = !branch, lineHeight = 1.34f)
                        }
                        WpIconView(if(selected) WpIcons.chevronDown else WpIcons.chevronRight,body,dim)
                    }
                    if(i != 2) Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                }
            }
            COMPARE -> {
                val w = when {tv -> 191; view.short -> 68; tight -> 98; view.wide -> 142; view.split -> 154; else -> 74}
                Row(Modifier.fillMaxWidth(),horizontalArrangement = Arrangement.spacedBy(if(tv) 42.dp else 14.dp)) {
                    listOf(0,3).forEachIndexed { i, id ->
                        Column(Modifier.weight(1f).action(titles[id], shape) { thread.event=i },
                            horizontalAlignment=Alignment.CenterHorizontally) {
                            Jacket(id, w)
                            WpText(if(i == 0) "The deadline" else "The cause", if(tv) 35f else 19f, ink,
                                Modifier.padding(top=12.dp),book=true)
                            WpText(if(i == 0) "Chapter 2" else "Chapter 1", if (tv) 23f else 14f,
                                if(thread.event==i) gold else dim, Modifier.padding(top=5.dp))
                        }
                    }
                }
                Spacer(Modifier.height(gap))
                WpText(if(thread.event==0) "“One hour for each line.”" else "“As the Moon pulls on the ocean, the level of the water changes.”",
                    if(tv) 38f else 21f,ink,Modifier.fillMaxWidth(),book=true,italic=true,align=TextAlign.Center)
            }
            QUIZ -> {
                listOf(BOOK,"A World of Tides").forEachIndexed { i, text ->
                    val selected = thread.choice == i
                    val color = if(selected) gold else ink
                    Row(Modifier.fillMaxWidth().action(text, shape, initial = tv && thread.choice < 1 && i == thread.choice + 1) { thread.choice=i }
                        .background(if(selected) gold.copy(.11f) else ink.copy(.055f),shape)
                        .padding(if(tv) 22.dp else 12.dp), verticalAlignment=Alignment.CenterVertically,
                        horizontalArrangement=Arrangement.spacedBy(15.dp)) {
                        Jacket(if(i==0) 0 else 3, if(tv) 64 else 32)
                        WpText(text,body,color,Modifier.weight(1f))
                        if(selected) WpIconView(if(i==1) WpIcons.check else WpIcons.rotateCcw,body,color)
                    }
                    Spacer(Modifier.height(gap))
                }
                if(thread.choice >= 0) WpText(if(thread.choice == 1) "Exactly. Cal West explains the Moon’s pull."
                    else "That’s the story. Which author explains the science?",body,gold,lineHeight=1.45f)
            }
            GUIDE -> {
                for ((headingText, detail) in listOf("In the novel" to "Count the lines on Elin’s map to find the hours before the gate closes.",
                    "In nature" to "The Moon’s gravity contributes to the changing water level.",
                    "Test yourself" to "Why would a tide chart matter to Mara?")) {
                    WpText(headingText,body,gold)
                    WpText(detail,if(tv) 35f else 21f,ink,Modifier.padding(top=6.dp,bottom=gap),book=true,lineHeight=1.34f)
                }
            }
        }
    }
}
