package wordperch.ui.screens.study

import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.snapshots.SnapshotStateList
import wordperch.study.ModelOption
import wordperch.study.PreparedStudy
import wordperch.study.StudyRequest
import wordperch.study.StudySave
import wordperch.study.StudySource
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Route

internal val LocalSavedParagraphs = compositionLocalOf<SnapshotStateList<StudySave>> {
    error("Saved paragraph controls require a study session")
}

/** One navigation hop, in memory only. Keep the approved identifiers and presentation,
 * never a preview, model output, free-form question or credential. */
internal class StudyReturn(
    val book: String, val revision: Int?, val request: StudyRequest, plan: PreparedStudy,
    val cursor: Int, val saved: List<StudySave>, highlight: PreparedStudy? = null, val comparison: ComparisonReturn? = null,
    val quizSession: String? = null, val parent: StudyReturn? = null,
    val listening: StudyListenPoint? = null,
) {
    val origin: StudyRequest get() = parent?.request ?: request
    val plan = plan.copy(preview = null)
    val highlight = highlight?.copy(preview = null)
}

internal class ComparisonReturn(
    plan: PreparedStudy, val selected: ModelOption, val firstIndex: Int, val secondIndex: Int, val showOther: Boolean,
) {
    val plan = plan.copy(preview = null)
}

internal fun AppModel.showCitation(book: AskBook, source: StudySource, previous: StudyReturn?) {
    val origin = route
    if (origin is Route.Reader) askPane = null
    openPassage(book.id, book.title, "${source.href}#${source.start}", source.quote, source.end)
    studyReturn = previous
}
