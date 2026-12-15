package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

/** Type remains legible when the library supplies only a name. */
@Composable
internal fun Monogram(name: String, diameter: Dp, author: Boolean = false) {
    val text = name.split(" ").take(2).joinToString("") { it.take(1) }
    val tint = if (author) gold else ink
    Box(Modifier.size(diameter).background(Brush.linearGradient(listOf(tint.copy(.16f), tint.copy(.045f))), pill)
        .border(1.dp, Brush.linearGradient(listOf(tint.copy(.32f), hairline)), pill), Alignment.Center) {
        WpText(text, diameter.value * if (text.length == 1) .48f else .355f, tint, book = true)
    }
}

/** Author is always available. Only characters established in this edition get a link. */
@Composable
internal fun TitlePeople(c: Conversation, data: TitleContent, modifier: Modifier, returnTo: String?) {
    val author = data.subtitle ?: return
    val tv = wp.isTv
    val cast = data.knownCharacters
    val diameter = when { tv -> 108.dp; view.short -> 45.dp; view.split -> 68.dp; else -> 54.dp }
    val inset = if (tv) 10.dp else 5.dp
    val nameSize = when { tv -> 26f; view.short || view.w <= 402 -> 13f; view.split -> 16f; else -> 14f }
    val wide = view.wide || view.short
    @Composable fun credit(name: String, id: Int?, slot: Modifier) {
        val label = if (id == null) "About $name" else name
        Column(slot.action(label, shape, initial = label == returnTo) {
            c.journey.returnCredit = label
            if (id == null) c.visit(AUTHOR) else c.study.show(StudyPage.BIO, id)
        }.padding(vertical = inset), horizontalAlignment = Alignment.CenterHorizontally) {
            Monogram(name, diameter, author = id == null)
            WpText(name, nameSize, ink, Modifier.padding(top = inset * 1.45f), FontWeight.Medium, align = TextAlign.Center)
            val role = when (id) { null -> "Author"; 0 -> "Map reader"; 1 -> "Gatekeeper"; else -> "Mapmaker" }
            WpText(role, nameSize * .91f, wp.colors.text2, Modifier.padding(top = 2.dp), align = TextAlign.Center)
        }
    }
    if (cast.isEmpty()) {
        Row(modifier.heightIn(min = if (tv) 78.dp else 48.dp)
            .action("About $author", initial = returnTo == "About $author") {
                c.journey.returnCredit = "About $author"
                c.visit(AUTHOR)
            }.padding(horizontal = inset * 2), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(inset * 1.6f)) {
            WpText("By $author", nameSize + 2, ink, weight = FontWeight.Medium)
            WpIconView(WpIcons.chevronRight, nameSize, wp.colors.text2)
        }
    } else {
        val width = (diameter + if (tv) 58.dp else 38.dp) * (cast.size + 1)
        Row(modifier.widthIn(max = width).fillMaxWidth(),
            horizontalArrangement = if (wide) Arrangement.End else Arrangement.Center) {
            credit(author, null, Modifier.weight(1.35f))
            for (id in cast) credit(people[id].name, id, Modifier.weight(1f))
        }
    }
}

/** Earlier visits have a local, cited profile with no routes to later chapter-seven insights. */
@Composable
internal fun EarlyProfile(c: Conversation, data: TitleContent, id: Int) {
    val event = moments[if (id == 1) 1 else 0]
    val person = people[id]
    Box(Modifier.fillMaxSize().background(canvas)) {
        CoverLight(data.id, false)
        Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter), horizontalAlignment = Alignment.CenterHorizontally) {
            Top(c, data.title)
            Column(Modifier.widthIn(max = if (wp.isTv) 1100.dp else 620.dp).weight(1f).verticalScroll(rememberScrollState())
                .padding(vertical = gap), verticalArrangement = Arrangement.spacedBy(gap, Alignment.CenterVertically)) {
                Monogram(person.name, if (wp.isTv) 124.dp else 84.dp)
                Heading(person.role, person.name, event.detail)
                Quote("Chapter " + event.chapter, event.passage)
                Action(WpIcons.chevronLeft, "Back to the book", true) { c.back() }
            }
        }
    }
}

@Composable
internal fun AuthorPage(c: Conversation) {
    val j = c.journey
    val id = j.book
    val name = authors[id]
    val books = sampleBooks.indices.filter { authors[it] == name }.sortedBy { sampleBooks[it].year }
    val tv = wp.isTv
    val wide = view.wide || view.short
    val width = when {
        tv -> 254
        view.short -> 105
        wide -> (view.w * .153f).toInt()
        view.split -> 182
        else -> 111
    }
    val harbour = name == authors.first()
    val introduction = if (harbour) {
        "Mae Linden writes mysteries set along the coast. In her Harbour novels, a lighthouse and a river gate hold the secrets of two families."
    } else sampleBooks[id].genre
    val shelf = if (books.size == 1) "1 book in your library" else "${books.size} books in your library"
    val spacing = if (view.short) 12.dp else titleGap * .75f
    var options by remember { mutableStateOf(false) }

    @Composable fun profile() {
        Monogram(name, when { tv -> 158.dp; view.short -> 68.dp; else -> 90.dp }, true)
        WpText(name, if (tv) 82f else titleSize, ink, book = true, align = TextAlign.Center, lineHeight = 1.12f)
        WpText(introduction, bodySize, wp.colors.text2, align = TextAlign.Center, lineHeight = 1.42f)
    }
    @Composable fun works() {
        WpText(shelf, meta, ink, weight = FontWeight.Medium)
        Row(Modifier.padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(spacing)) {
            books.forEach { book ->
                Column(Modifier.width((width + 24).dp).action(titles[book], shape, initial = id == book) {
                    j.book = book
                    c.visit(DETAIL)
                }.padding(vertical = 9.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Jacket(book, width)
                    WpText(titles[book], meta, ink, Modifier.padding(top = 12.dp), FontWeight.Medium, align = TextAlign.Center)
                    WpText(sampleBooks[book].year.toString(), meta, wp.colors.text2)
                }
            }
        }
    }
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = titleInset), horizontalAlignment = Alignment.CenterHorizontally) {
        Top(c, "Author") {
            Button(if (options) WpIcons.x else WpIcons.ellipsis, "Author options", size = if (tv) 68 else 44,
                glyph = if (tv) 32 else 21) { options = !options }
        }
        if (options) {
            Column(Modifier.widthIn(max = if (tv) 1040.dp else 680.dp).fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (harbour) c.to(ENRICH, icon = WpIcons.userRound)
                c.to(CORRECT, "Check sources and suggested changes", WpIcons.info)
            }
        }
        val rhythm = Arrangement.spacedBy(spacing, Alignment.CenterVertically)
        val body = Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical = spacing)
        if (wide) {
            Row(body.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(titleGap * 2)) {
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = rhythm) {
                    profile()
                }
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = rhythm) {
                    works()
                }
            }
        } else {
            Column(body.widthIn(max = 620.dp).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = rhythm) {
                profile()
                Spacer(Modifier.height(spacing * .45f))
                works()
            }
        }
    }
}
