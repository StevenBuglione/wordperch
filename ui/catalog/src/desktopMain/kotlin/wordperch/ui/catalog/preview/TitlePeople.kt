package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

/** Keep the title free of avatar buttons. The compact credit opens the full cast on this page. */
@Composable
internal fun TitleCredits(c: Conversation, data: TitleContent, modifier: Modifier, returnTo: String?, showCast: () -> Unit) {
    val author = data.subtitle ?: return
    val cast = data.knownCharacters
    val tv = wp.isTv
    val wide = view.wide || view.short
    val label = "About $author"
    val type = when { tv -> 27f; view.short -> 14f; view.split -> 17f; else -> 15f }
    Column(modifier, horizontalAlignment = if (wide) Alignment.Start else Alignment.CenterHorizontally) {
        @Composable fun line(text: String, name: String, initial: Boolean, go: () -> Unit) {
            Row(Modifier.heightIn(min = if (tv) 62.dp else 44.dp).action(name, initial = initial, click = go)
                .padding(horizontal = 7.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText(text, type, wp.colors.text2, Modifier.weight(1f, false), lineHeight = 1.2f)
                WpIconView(WpIcons.chevronRight, type * .89f, dim, Modifier.padding(start = 5.dp))
            }
        }
        line("By $author", label, returnTo == label) {
            c.journey.returnCredit = label
            c.visit(AUTHOR)
        }
        if (wide && cast.isNotEmpty()) line("Featuring " + cast.joinToString { people[it].name },
            "Show characters", false, showCast)
    }
}

@Composable
internal fun CastShelf(c: Conversation, data: TitleContent, first: Modifier, returning: String?) {
    if (data.knownCharacters.isEmpty()) return
    val tv = wp.isTv
    val width = when { tv -> 246; view.split -> 148; view.short -> 106; else -> 100 }
    val diameter = (width * .90f).dp
    val spacing = if (tv) 36.dp else 14.dp
    val scroll = c.journey.shelfScroll("cast/${data.id}")
    Row(Modifier.fillMaxWidth().padding(horizontal = titleInset), verticalAlignment = Alignment.CenterVertically) {
        SectionName("Characters & author")
        Spacer(Modifier.weight(1f))
        ShelfArrows("characters", scroll, width.dp + spacing, titleInset)
    }
    Row(Modifier.fillMaxWidth().horizontalScroll(scroll).padding(horizontal = titleInset, vertical = spacing * .65f),
        horizontalArrangement = Arrangement.spacedBy(spacing)) {
        val cast = data.knownCharacters
        for (id in cast + listOf(null)) {
            val character = id?.let { people[it] }
            val name = character?.name ?: data.subtitle ?: continue
            val mark = character?.mark ?: StoryMark.QUILL
            val label = if (id == null) "Author profile" else name
            Column(Modifier.width(width.dp).then(if (id == cast.first()) first else Modifier)
                .action(label, shape, initial = returning == label) {
                    c.journey.returnCredit = label
                    if (id == null) c.visit(AUTHOR) else c.study.show(StudyPage.BIO, id)
                }.padding(vertical = 5.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                PersonBadge(mark, diameter)
                WpText(name, when { tv -> 30f; view.split -> 18f; else -> 15f }, ink,
                    Modifier.padding(top = spacing * .65f), FontWeight.Medium, align = TextAlign.Center)
                WpText(mark.role, if (tv) 25f else if (view.split) 16f else 13f, wp.colors.text2,
                    Modifier.padding(top = 3.dp), align = TextAlign.Center)
            }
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
                PersonBadge(person.mark, if (wp.isTv) 124.dp else 84.dp)
                Heading(person.role, person.name, event.detail)
                Quote("Chapter " + event.chapter, event.passage)
                Action(WpIcons.chevronLeft, "Back to the book", true) { c.back() }
            }
        }
    }
}
