package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import wordperch.study.QualityCheck
import wordperch.study.QualityReport
import wordperch.study.StudyPage
import wordperch.study.StudyRequest
import wordperch.study.StudySource
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt

/** Plain words for the first check a result failed. Never repeats any of the hidden answer. */
internal fun QualityReport.plainReason(): String = when (checks.firstOrNull()) {
    QualityCheck.Fence -> "It mentioned something outside what you’ve read."
    QualityCheck.Quote, QualityCheck.Citation -> "It quoted or pointed to words that aren’t in your book."
    QualityCheck.Action -> "It contained a link or an instruction."
    QualityCheck.Answerable -> "A question didn’t have one clear answer in its passage."
    QualityCheck.Budget -> "It was too long to read comfortably."
    QualityCheck.Substance -> "It mostly repeated the passage instead of explaining it."
    QualityCheck.Schema, null -> "It wasn’t in a form WordPerch can show."
}

/** Passages a failed result was built from: the selected passage for Explain, every excerpt otherwise. */
internal fun StudyPage.fallbackSources(): List<StudySource> = if (mode == "explain") sources.takeLast(1) else sources

/**
 * A result below the quality bar (#64). The generated part is hidden, and the reader sees the passages
 * it came from with plain controls. Nothing is saved or graded, and no request is sent unless the
 * reader chooses one. Uses no animation, so Reduce Motion has nothing to change.
 */
@Composable
internal fun StudyFallback(
    model: AppModel, book: AskBook, page: StudyPage, request: StudyRequest, report: QualityReport,
    usePassages: (() -> Unit)?, read: (StudySource) -> Unit, done: () -> Unit,
) {
    val c = wp.colors
    val tv = wp.isTv
    val k = if (tv) 1.55f else 1f
    val first = remember { FocusRequester() }
    val width = Modifier.widthIn(max = if (tv) 1120.dp else 680.dp)
    StudyBand(model, book, width) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            val width = if (tv) 108.dp else 64.dp
            WpCover(book.title, dimensions = DpSize(width, width * 1.5f), radius = 8.dp) { CoverArt(model, book.id) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                WpText(book.title, 16f * k, c.text2, maxLines = 2)
                WpText("Showing the original passages", 26f * k, c.text1, Modifier.semantics { heading() }, book = true)
            }
        }
        val what = when (request.mode) { "quiz" -> "These questions"; "recap" -> "This recap"; else -> "This explanation" }
        WpText("$what didn’t pass WordPerch’s checks, so ${if (request.mode == "quiz") "they aren’t" else "it isn’t"} shown. " +
            report.plainReason() + " Nothing was saved, and no new request was sent.",
            17f * k, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.4f)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (usePassages != null) {
                WpButton(if (request.mode == "quiz") "Quiz from passages" else "Use passages", usePassages,
                    Modifier.focusRequester(first), compact = !tv)
                WpButton("Done", done, kind = ButtonKind.SECONDARY, compact = !tv)
            } else WpButton("Done", done, Modifier.focusRequester(first), compact = !tv)
        }
    }
    for (source in page.fallbackSources()) {
        Column(width.fillMaxWidth().clip(RoundedCornerShape(22.dp)).background(c.raised).padding(if (tv) 30.dp else 20.dp),
            verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
            WpText("Chapter ${source.chapter}", 14f * k, c.text2, weight = FontWeight.SemiBold)
            WpText(source.quote, (if (source.quote.length > 210) 19f else 21f) * k, c.text1, book = true, lineHeight = 1.38f)
            WpButton("Read passage", { read(source) }, Modifier.semantics {
                contentDescription = "Read passage in chapter ${source.chapter}"
            }, icon = WpIcons.bookOpen, kind = ButtonKind.SECONDARY, compact = true)
        }
    }
    LaunchedEffect(Unit) { if (tv) first.requestFocus() }
}
