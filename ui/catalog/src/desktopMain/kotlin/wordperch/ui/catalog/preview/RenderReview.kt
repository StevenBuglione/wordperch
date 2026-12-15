package wordperch.ui.catalog.preview

import androidx.compose.foundation.background
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.text.TextRange
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import org.jetbrains.skia.EncodedImageFormat
import wordperch.ui.kit.LocalTextOverflow
import wordperch.ui.tokens.Device
import java.io.File

internal fun reviewFrames(filter: String?): List<Viewport> {
    if (filter.isNullOrBlank()) return Viewport.entries
    return filter.split(',').map { Viewport.valueOf(it.trim().uppercase()) }.distinct()
}

/** Reuse the catalog's sharded runner. These scenes must never load a real library or session. */
internal fun renderReview(folder: File) {
    folder.mkdirs()
    val (shard, count) = (System.getenv("WP_SHARD") ?: "0/1").split('/').map(String::toInt)
    val frames = reviewFrames(System.getenv("WP_REVIEW_FRAMES"))
    when (System.getenv("WP_CHAT_PREVIEW")) {
        "reading", "reading-motion" -> {
            readingRoute(folder, shard, count, System.getenv("WP_CHAT_PREVIEW") == "reading-motion")
            return
        }
        "journeys" -> {
            val only = System.getenv("WP_FLOWS")?.split(',')
            if (only==listOf("NOTEBOOK_TOOLS")) {
                var index=0
                for (frame in frames) for (example in Workshop.entries) {
                    if (index++ % count != shard) continue
                    val c=example.example()
                    val companion=frame==Viewport.TV
                    val display=if (companion) Viewport.PHONE else frame
                    if (companion) {
                        c.link=PhoneLink.CONNECTED
                        c.journey.privateTask=Place.EDITOR
                    }
                    val name=frame.name.lowercase()+"-workshop-"+example.name.lowercase()
                    capture(folder,name,display.w,display.h) {
                        if (companion) Companion(c,true) else Review(c,display,paper=false,still=true)
                    }
                }
                return
            }
            val notebook = only == listOf("NOTEBOOK_TOUR")
            if (notebook || only == listOf("ASK_TOUR")) {
                val stops = System.getenv(if (notebook) "WP_NOTE_STEPS" else "WP_ASK_STEPS")?.split(',')?.map(String::toInt)
                var index = 0
                for (frame in frames) {
                    val tour = ReviewTour()
                    tour.start(if (notebook) TourMode.NOTEBOOK else TourMode.ASK, frame, play = false)
                    for ((i, step) in tour.steps.withIndex()) {
                        if (stops != null && i !in stops || index++ % count != shard) continue
                        tour.seek(i)
                        val c = checkNotNull(tour.current)
                        val display = if (step.phone) Viewport.PHONE else step.frame
                        val name = frame.name.lowercase() + (if (notebook) "-note-" else "-ask-") + i.toString().padStart(2, '0')
                        capture(folder, name, display.w, display.h) {
                            if (step.phone) Companion(c, true) else Review(c, display, paper=false, still=true)
                        }
                    }
                }
                return
            }
            if (only == listOf("WEB_SEARCH_MOTION")) {
                var index = 0
                for (frame in frames.filter { it.web }) for (shelf in listOf(Place.HOME, Place.LIBRARY)) {
                    if (index++ % count != shard) continue
                    val c = sampleAt(shelf)
                    val label = "${frame.name.lowercase()}-${shelf.name.lowercase()}-search"
                    capture(folder, label, frame.w, frame.h, frames = 96, advance = { tick ->
                        when (tick) {
                            12 -> c.journey.search(quick = true)
                            30 -> c.journey.catalogSearch.type("nor")
                            40 -> c.journey.catalogSearch.type("north")
                            68 -> c.back()
                        }
                    }) { Review(c, frame, paper = false, still = false) }
                }
                return
            }
            if (only == listOf("SEARCH_MOTION")) {
                for ((i, frame) in frames.withIndex()) {
                    if (i % count != shard) continue
                    val c = sampleAt(Place.FIND)
                    val search = c.journey.catalogSearch
                    search.type("north")
                    val match = lookup(c.journey, "north").first { it.name == "Northbound" }
                    val scale = if (frame.device == Device.PHONE && !frame.short) 2 else 1
                    val label = frame.name.lowercase() + "-lookup"
                    capture(folder, label, frame.w * scale, frame.h * scale, scale.toFloat(),
                        frames = 108, advance = { tick ->
                            when (tick) {
                                20 -> search.open(c, match)
                                75 -> c.back()
                            }
                        }) { Review(c, frame, paper = false, still = false) }
                }
                return
            }
            var index = 0
            for (frame in frames) for (p in Place.entries) {
                if (only != null && p.name !in only && p.shelf.name !in only) continue
                if (index++ % count != shard) continue
                val c = sampleAt(p)
                val tag = frame.name.lowercase() + "-" + p.name.lowercase()
                val scale = if (frame.device == Device.PHONE) 2 else 1
                if (frame == Viewport.TV && c.lab.visible && (c.lab.privatePage || c.lab.paired)) {
                    c.lab.paired = true
                    capture(folder,"personal-"+p.name.lowercase(),804,1748,2f) { Companion(c,true) }
                }
                if (frame == Viewport.TV && p.privateOnTv()) {
                    c.link = PhoneLink.CONNECTED
                    c.journey.privateTask = p
                    capture(folder, "personal-" + p.name.lowercase(), 804, 1748, 2f) { Companion(c, true) }
                    c.journey.privateTask = null
                    if (p == Place.CHATS) c.link = PhoneLink.OFF
                }
                for (paper in listOf(false, true)) capture(folder, tag + if (paper) "-paper" else "-dark",
                    frame.w * scale, frame.h * scale, scale.toFloat()) {
                    Review(c, frame, paper, still = true)
                }
                if (p == Place.FIND || p == Place.SERIES) {
                    fun extra(label: String, sample: Conversation) {
                        capture(folder, "$tag-$label", frame.w * scale, frame.h * scale, scale.toFloat()) {
                            Review(sample, frame, paper = false, still = true)
                        }
                    }
                    if (p == Place.FIND) {
                        for ((label, query) in listOf("results" to "north", "author" to "mae", "typo" to "nroth line", "empty" to "winter sun"))
                            extra(label, sampleAt(p).apply { journey.catalogSearch.type(query) })
                        fun find(label: String, query: String, set: CatalogSearch.() -> Unit = {}) {
                            extra(label, sampleAt(p).apply { journey.catalogSearch.apply { type(query); set() } })
                        }
                        find("typing", "nor") { editing = true }
                        find("recall", voiceSample)
                        find("next", "What comes after Signal Fire?")
                        find("person", "Jory")
                        find("passage", "one hour for each line")
                        find("voice", "") { voice = true }
                        find("returned", "lighthouse") { selected = "Book · The Last Light" }
                        if (frame == Viewport.TV) {
                            val shared = sampleAt(p).apply { phoneSearch() }
                            extra("pair", shared)
                            capture(folder, "personal-find-pair", 804, 1748, 2f) { Companion(shared, true) }
                        } else {
                            find("recent", "") { recent.addAll(listOf("The North Line", "Lighthouse")) }
                            find("notes", "trust") { includeNotes = true }
                        }
                        if (frame == Viewport.WEB) find("quick", "north") { quick = true }
                    } else {
                        extra("new", sampleAt(p).apply { journey.startFresh() })
                        extra("next", sampleAt(p).apply { journey.seriesVisit!!.complete(journey, northLine[2]) })
                        extra("complete", sampleAt(p).apply { northLine.forEach { journey.markRead(it) } })
                        extra("missing", sampleAt(Place.HOME).apply { openSeries("The Glass House") })
                    }
                }
                if (p == Place.AUTHOR) {
                    for (page in listOf("Books", "The North Line")) {
                        val sample = sampleAt(p)
                        if (page == "Books") sample.journey.authorVisit?.open(page) else sample.openSeries(page)
                        val suffix = if (page == "Books") "all" else "series"
                        capture(folder, "$tag-$suffix", frame.w * scale, frame.h * scale, scale.toFloat()) {
                            Review(sample, frame, paper = false, still = true)
                        }
                    }
                }
                if (p == Place.DETAIL) {
                    val sample = sampleAt(p).apply { journey.revealCast = true }
                    capture(folder, "$tag-cast", frame.w * scale, frame.h * scale, scale.toFloat()) {
                        Review(sample, frame, paper = false, still = true)
                    }
                }
                if (p == Place.FOCUS) {
                    c.journey.beat = 20
                    c.journey.playing = true
                    capture(folder, "$tag-playing", frame.w * scale, frame.h * scale, scale.toFloat()) {
                        Review(c, frame, paper = false, still = true)
                    }
                }
            }
            return
        }
        "brainstorm-motion" -> {
            if (shard==0) brainstormMotion(folder)
            return
        }
        "explorer-motion" -> {
            if (shard == 0) explorerMotion(folder)
            return
        }
        "study-motion" -> {
            if (shard == 0) studyMotion(folder)
            return
        }
        "paired" -> {
            if (shard == 0) pairedMotion(folder)
            return
        }
        "motion" -> {
            if (shard == 0) {
                val c = Conversation(Scene.VOICE)
                capture(folder, "voice", 804, 1748, 2f, 240) { Review(c, Viewport.PHONE, false, false) }
            }
            return
        }
    }
    var index = 0
    for (frame in frames) {
        val scale = if (frame.device == Device.PHONE) 2 else 1
        for (scene in Scene.entries) {
            if (!scene.supports(frame) || index++ % count != shard) continue
            val sample = Conversation(scene).startScene(frame, scene)
            val tag = frame.name.lowercase() + "-" + scene.name.lowercase()
            if (scene == Scene.HANDOFF) {
                capture(folder, "controller-handoff", 804, 1748, 2f) { Companion(sample, true) }
                sample.study.privatePassage = 0
                capture(folder, "controller-passage", 804, 1748, 2f) { Companion(sample, true) }
            }
            if (frame == Viewport.TV && scene in listOf(Scene.PAIR, Scene.REMOTE, Scene.VOICE,
                    Scene.LISTEN, Scene.CHAT, Scene.QUIZ, Scene.SOURCE)) {
                val paired = Conversation(scene).startScene(frame, scene)
                if (scene != Scene.PAIR) paired.link = PhoneLink.CONNECTED
                if (scene == Scene.SOURCE) paired.surface = Surface.VOICE
                capture(folder, "controller-" + scene.name.lowercase(), 804, 1748, 2f) { Companion(paired, true) }
            }
            for (paper in listOf(false, true)) {
                if (paper && (scene == Scene.VOICE || scene == Scene.LISTEN)) continue
                val name = tag + if (paper) "-paper" else "-dark"
                capture(folder, name, frame.w * scale, frame.h * scale, scale.toFloat()) {
                    Review(sample, frame, paper, still = true)
                }
            }
        }
    }
}

/** Script a silent walkthrough with the same shared state and transitions as the interactive pair. */
private fun pairedMotion(folder: File) {
    val c = Conversation(Scene.PAIR)
    capture(folder, "paired", 1600, 768, frames = 360, advance = { frame ->
        when (frame) {
            52 -> c.link = PhoneLink.CONNECTED
            97 -> c.talk()
            145 -> c.speaking = true
            226 -> c.panel = Panel.SOURCE
            287 -> { c.panel = null; c.surface = Surface.CHAT }
        }
    }) {
        Row(Modifier.fillMaxSize().background(Color(0xff202124)), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceEvenly) {
            Box(Modifier.size(1200.dp, 675.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(.625f)) { Review(c, Viewport.TV, false, false) }
            }
            Box(Modifier.size(312.dp, 678.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(.776f)) { Companion(c, false) }
            }
        }
    }
}

@OptIn(ExperimentalComposeUiApi::class)
private fun capture(folder: File, name: String, w: Int, h: Int, density: Float = 1f,
                    frames: Int = 1, advance: (Int) -> Unit = {}, content: @Composable () -> Unit) {
    val overflow = mutableSetOf<String>()
    val scene = ImageComposeScene(w, h, Density(density)) {
        CompositionLocalProvider(LocalTextOverflow provides { overflow.add(it) }, content = content)
    }
    try {
        repeat(5) { scene.render(it * 100_000_000L).close() }
        repeat(frames) { i ->
            advance(i)
            val file = if (frames > 1) "$name-" + i.toString().padStart(3, '0') else name
            scene.render(500_000_000L + i * 1_000_000_000L / 30).use { pixels ->
                pixels.encodeToData(EncodedImageFormat.PNG)!!.use { data ->
                    File(folder, "$file.png").writeBytes(data.bytes)
                }
            }
        }
        check(overflow.isEmpty()) { "Clipped type in $name: $overflow" }
        println("Rendered $name")
    } finally {
        scene.close()
    }
}

/** A single conversation. Cuts between device frames are editorial, inside each frame it is Compose. */
private fun studyMotion(folder: File) {
    val c = Conversation(Scene.HANDOFF)
    val s = c.study
    val tablet = androidx.compose.runtime.mutableStateOf(false)
    capture(folder, "study", 1440, 810, frames = 600, advance = { frame ->
        when (frame) {
            66 -> s.show(StudyPage.MOMENTS, 1)
            132 -> s.privatePassage = 1
            205 -> { s.privatePassage = null; s.show(StudyPage.MOMENTS, 2) }
            269 -> { tablet.value = true; s.show(StudyPage.QUIZ) }
            327 -> s.answer(0)
            380 -> s.show(StudyPage.HELP)
            453 -> s.back()
            475 -> s.answer(1)
            529 -> s.next()
        }
    }) {
        Box(Modifier.fillMaxSize().background(Color(0xff18191b)), Alignment.Center) {
            if (tablet.value) {
                Box(Modifier.size(1146.dp, 800.dp)) {
                    CompositionLocalProvider(LocalDensity provides Density(.96f)) { Review(c, Viewport.TABLET, false, false) }
                }
            } else {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceEvenly) {
                    Box(Modifier.size(1056.dp, 594.dp)) {
                        CompositionLocalProvider(LocalDensity provides Density(.55f)) { Review(c, Viewport.TV, false, false) }
                    }
                    Box(Modifier.size(337.dp, 734.dp)) {
                        CompositionLocalProvider(LocalDensity provides Density(.84f)) { Companion(c, false) }
                    }
                }
            }
        }
    }
}

/** The same local book with a pinned header, profile menu and two evidence paths. */
private fun explorerMotion(folder: File) {
    val c = sampleAt(Place.HOME)
    val s = c.study
    capture(folder, "explorer", 1440, 810, .75f, frames = 492, advance = { frame ->
        when (frame) {
            55 -> c.visit(Place.PROFILE)
            101 -> c.back()
            114 -> c.visit(Place.MIX)
            169 -> s.browse()
            219 -> s.show(StudyPage.BIO)
            287 -> s.show(StudyPage.BOND)
            341 -> s.show(StudyPage.BOND,1)
            392 -> s.show(StudyPage.PASSAGE,0)
            449 -> s.back()
        }
    }) { Review(c, Viewport.TV, false, false) }
}


private fun brainstormMotion(folder: File) {
    val c=sampleAt(Place.IDEAS)
    val interval=75
    capture(folder,"brainstorm",1280,800,1280f/1440f,frames=demoTurns.size*interval,advance={ i ->
        if (i%interval==0 && i>0) c.lab.playTurn(i/interval)
    }) {
        Review(c,Viewport.WEB,false,false)
    }
}

/** Capture the same route used by the Playground controls, including the return. */
private fun readingRoute(folder: File, shard: Int, count: Int, motion: Boolean) {
    val devices = if (motion) listOf(Viewport.PHONE, Viewport.WEB, Viewport.TV) else reviewFrames(System.getenv("WP_REVIEW_FRAMES"))
    for ((index, frame) in devices.withIndex()) {
        if (index % count != shard) continue
        val name = "reading-" + frame.name.lowercase()
        val c = sampleAt(Place.PAGE)
        if (motion) {
            val density = when (frame) {
                Viewport.PHONE -> 1f
                Viewport.TV -> 2f/3f
                else -> 1280f/1440f
            }
            val h = when (frame) { Viewport.PHONE -> 874; Viewport.TV -> 720; else -> 800 }
            c.walk.next(c)
            val beats = listOf(42, 95, 187, 241, 338, 410, 500, 575, 623)
            capture(folder, name, if (frame == Viewport.PHONE) 402 else 1280, h,
                density, frames = 681, advance = { if (it in beats) c.walk.next(c) }) {
                Review(c, frame, paper = false, still = false)
            }
        } else {
            val scale = if (frame.device == Device.PHONE) 2 else 1
            val chat = Conversation(Scene.CHAT).startScene(frame,Scene.CHAT)
            for (i in 0..3) {
                when (i) {
                    1 -> chat.visualQuestion("Show me a timeline")
                    2 -> chat.lab.go(Place.PROOF, proof=0)
                    3 -> chat.lab.back()
                }
                for (paper in listOf(false, true)) capture(folder,
                    "regular-" + frame.name.lowercase() + "-$i-" + if (paper) "paper" else "dark",
                    frame.w*scale, frame.h*scale, scale.toFloat()) { Review(chat, frame, paper, true) }
            }
            for (i in c.walk.labels.indices) {
                c.walk.next(c)
                for (paper in listOf(false, true)) capture(folder, "$name-$i-" + if (paper) "paper" else "dark",
                    frame.w*scale, frame.h*scale, scale.toFloat()) { Review(c, frame, paper, true) }
            }
        }
    }
}

/** Extra evaluation states, independent of the five scripted stories. */
private enum class Workshop {
    START, STUDY, SELECTION, TABLE, SOURCES, SYNTHESIS, CONNECTIONS, RECALL, MARKDOWN;
    fun example(): Conversation {
        val c=sampleAt(Place.BOOKS)
        c.newNote(loose=true)
        val n=c.journey.journal
        val p=n.current
        p.heading.setTextAndPlaceCursorAtEnd("The last crossing")
        val first="Elin gives Mara time to make a choice."
        val next="The rising tide sets a deadline."
        when (this) {
            START -> n.panel=JournalPanel.PATTERN
            STUDY -> {
                p.addPattern(ReadingPattern.CORNELL)
                p.text.setTextAndPlaceCursorAtEnd("What changes when the water rises?")
                p.order[3].text.setTextAndPlaceCursorAtEnd("The route across the flats disappears.")
            }
            SELECTION -> {
                p.text.setTextAndPlaceCursorAtEnd(first)
                p.parts.add(blockOf("Paragraph",next))
                p.parts.add(blockOf("Paragraph","What would it cost Jory to wait?"))
                p.draft.continuous=ContinuousWriting(p).apply {
                    field.edit { selection=TextRange(16,first.length+16) }
                    emphasize("Highlight")
                }
            }
            TABLE -> {
                p.text.setTextAndPlaceCursorAtEnd("The hours matter for different reasons.")
                val b=blockOf("Table","Clue")
                p.insert(b)
                val grid=checkNotNull(b.table)
                grid.controls=true
                grid.cells[0][1].setTextAndPlaceCursorAtEnd("Meaning")
                grid.cells[1][0].setTextAndPlaceCursorAtEnd("The watch")
                grid.cells[1][1].setTextAndPlaceCursorAtEnd("A choice")
                grid.addRow()
                grid.cells[2][0].setTextAndPlaceCursorAtEnd("The tide")
                grid.cells[2][1].setTextAndPlaceCursorAtEnd("A deadline")
                grid.target=null
                grid.selected=grid.cells[1][1]
            }
            SOURCES -> {
                p.draft.pins.addAll(listOf(n.first,n.second))
                p.addPattern(ReadingPattern.ARGUMENT)
                p.text.setTextAndPlaceCursorAtEnd(first)
            }
            SYNTHESIS -> c.openNote(n.synthesize("What sets the deadline?",listOf(n.first,n.second,n.science)))
            CONNECTIONS -> {
                p.text.setTextAndPlaceCursorAtEnd(first)
                n.panel=JournalPanel.ORGANIZE
            }
            RECALL,MARKDOWN -> {
                p.text.setTextAndPlaceCursorAtEnd(next)
                p.insert(NoteBlock("Passage").apply { citation=n.first })
                p.insert(NoteBlock("Passage").apply { citation=n.second })
                if (this==MARKDOWN) n.panel=JournalPanel.MARKDOWN
                else n.prepareCard("What gives Mara a deadline?\nThe rising tide.")
            }
        }
        return c
    }
}
