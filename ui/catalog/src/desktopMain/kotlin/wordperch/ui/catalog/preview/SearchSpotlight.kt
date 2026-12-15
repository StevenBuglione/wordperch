package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

/** A single title can explain its match without a second navigation or a generated blurb. */
@Composable
internal fun Spotlight(c: Conversation, match: LibraryMatch) {
    val search = c.journey.catalogSearch
    val tv = wp.isTv
    val compact = view.w < 650
    val audio = match.kind != ResultKind.BOOK
    val book = if (audio) null else sampleBooks[match.id]
    val size = when {
        tv -> 263
        compact -> if (view.w < 380) 95 else 112
        view.short -> 109
        view.portraitTablet -> 193
        else -> (view.h * .25f).toInt().coerceIn(142, 248)
    }
    val space = when { tv -> 52.dp; compact -> 16.dp; else -> 30.dp }
    val title = when { tv -> 62f; compact -> 27f; view.short -> 31f; else -> 43f }
    val info = book?.let { "${it.author}  ·  ${it.year}" } ?: match.subtitle
    val description = book?.summary ?: audioSummaries[match.id]
    val reason = when {
        match.subtitle.startsWith("After ") -> match.subtitle
        match.subtitle.startsWith("Read last winter") -> "From your reading last winter"
        book?.series != null -> "${book.series}  ·  Book ${book.volume}"
        else -> book?.genre
    }
    val radius = RoundedCornerShape(if (tv) 32.dp else 22.dp)
    val inset = if (tv) 48.dp else if (compact) 16.dp else 28.dp
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())
        .padding(horizontal = if (tv) 22.dp else 2.dp, vertical = if (tv) 27.dp else 10.dp)) {
        Box(Modifier.widthIn(max = if (tv) 1160.dp else 980.dp).fillMaxWidth()
            .action(match.key, radius, initial = match.key == search.selected) { search.open(c, match) }
            .background(ink.copy(.05f), radius).border(1.dp, hairline, radius)) {
            Box(Modifier.matchParentSize().graphicsLayer { alpha = .65f }) { CoverLight(match.id, audio) }
            Column(Modifier.fillMaxWidth().padding(inset), verticalArrangement = Arrangement.spacedBy(if (tv) 26.dp else 16.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space),
                    verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.coverStop("match/" + match.key)) {
                        if (audio) Album(match.id, size) else Jacket(match.id, size)
                    }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 7.dp)) {
                        if (reason != null) WpText(reason, meta, gold, weight = FontWeight.Medium)
                        WpText(match.name, title, ink, book = true, lineHeight = 1.07f)
                        WpText(info, meta, wp.colors.text2)
                        if (!compact && !view.short) WpText(description, bodySize, ink,
                            Modifier.padding(top = 9.dp), lineHeight = 1.34f)
                        Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            WpText("View details", meta, ink, weight = FontWeight.SemiBold)
                            WpIconView(WpIcons.chevronRight, meta, wp.colors.text2)
                        }
                    }
                }
                if (compact || view.short) WpText(description, bodySize, ink, lineHeight = 1.31f)
            }
        }
        if (book != null && !view.short) {
            Spacer(Modifier.height(14.dp))
            book.series?.let { name ->
                ShelfLink(name, WpIcons.library) { c.openSeries(name) }
            }
            ShelfLink("More by " + book.author, WpIcons.userRound) {
                c.journey.book = match.id
                c.visit(Place.AUTHOR)
            }
        }
    }
}
