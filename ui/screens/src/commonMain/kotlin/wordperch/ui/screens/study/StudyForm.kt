package wordperch.ui.screens.study

import wordperch.study.StudyMarker
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.study_field_answer
import wordperch.ui.screens.resources.study_field_idea
import wordperch.ui.screens.resources.study_field_name_answer
import wordperch.ui.screens.resources.study_field_name_idea
import wordperch.ui.screens.resources.study_field_name_question
import wordperch.ui.screens.resources.study_field_name_reason
import wordperch.ui.screens.resources.study_field_name_tags
import wordperch.ui.screens.resources.study_field_name_thought
import wordperch.ui.screens.resources.study_field_question
import wordperch.ui.screens.resources.study_field_reason
import wordperch.ui.screens.resources.study_field_tags
import wordperch.ui.screens.resources.study_field_thought
import wordperch.ui.screens.resources.study_form_card
import wordperch.ui.screens.resources.study_form_note
import wordperch.ui.screens.resources.study_form_reflection
import wordperch.ui.screens.i18n.tr
import org.jetbrains.compose.resources.StringResource

/** OpenUI Entry forms use a closed set of native field bindings. Names, actions, validation,
 * IME handling and accessibility remain native. A stale or unknown form cannot replace the editor. */
internal enum class StudyField(val label: StringResource, val heading: StringResource) {
    Thought(Res.string.study_field_thought, Res.string.study_field_name_thought),
    Idea(Res.string.study_field_idea, Res.string.study_field_name_idea),
    Reason(Res.string.study_field_reason, Res.string.study_field_name_reason),
    Question(Res.string.study_field_question, Res.string.study_field_name_question),
    Answer(Res.string.study_field_answer, Res.string.study_field_name_answer),
    Tags(Res.string.study_field_tags, Res.string.study_field_name_tags),
}

internal enum class StudyForm(val key: String, private val title: StringResource, val marker: StudyMarker?) {
    Note("note", Res.string.study_form_note, null), Reflection("reflection", Res.string.study_form_reflection, StudyMarker.Reflection),
    Card("card", Res.string.study_form_card, StudyMarker.Flashcard);

    /** The form's name in the interface's language. */
    val label: String get() = tr(title)
}

internal val studyMarkers = StudyMarker.entries.map { it.tag }.toSet()

internal val defaultForms = mapOf(
    StudyForm.Note to listOf(StudyField.Thought, StudyField.Tags),
    StudyForm.Reflection to listOf(StudyField.Idea, StudyField.Reason, StudyField.Tags),
    StudyForm.Card to listOf(StudyField.Question, StudyField.Answer, StudyField.Tags),
)

internal fun studyForms(wire: Map<String, List<String>>): Map<StudyForm, List<StudyField>> {
    if (wire.isEmpty()) return defaultForms
    val forms = linkedMapOf<StudyForm, List<StudyField>>()
    for ((key, fields) in wire) {
        val mode = StudyForm.entries.firstOrNull { it.key == key } ?: continue
        val slots = fields.map { field -> StudyField.entries.firstOrNull { it.name == field } ?: return defaultForms }
        if (slots.filterNot { it == StudyField.Tags } != defaultForms.getValue(mode).dropLast(1) ||
            slots.distinct() != slots) return defaultForms
        forms[mode] = slots
    }
    return forms.takeIf { it.keys.containsAll(StudyForm.entries) } ?: defaultForms
}

/** Portable plain text, searchable by tag and readable by older clients and exports. */
internal data class StudyDraft(
    val mode: StudyForm, val front: String, val back: String = "", val saved: StudyMarker? = null,
) {
    val body: String get() {
        val marker = mode.marker
        if (marker == null) {
            if (saved == null || front.isBlank() || front.endsWith(saved.suffix)) return front
            return front + saved.suffix
        }
        // Use a Markdown divider for a multi-paragraph prompt, where a blank line is ambiguous.
        val divider = if ("\n\n" in front.trim()) "\n\n---\n\n" else "\n\n"
        return front.trim() + divider + back.trim() + marker.suffix
    }
    val complete: Boolean get() = mode == StudyForm.Note || (front.isNotBlank() && back.isNotBlank())
}

internal fun studyDraft(body: String): StudyDraft {
    val plain = StudyDraft(StudyForm.Note, body)
    val marker = StudyMarker.of(body) ?: return plain
    val text = body.removeSuffix(marker.suffix)
    if (marker == StudyMarker.Explanation || marker == StudyMarker.Recap) {
        return if (text.isBlank()) plain else StudyDraft(StudyForm.Note, text, saved = marker)
    }
    val mode = StudyForm.entries.first { it.marker == marker }
    val fields = text.split(if ("\n\n---\n\n" in text) "\n\n---\n\n" else "\n\n", limit = 2)
    if (fields.size != 2 || fields.any { it.isBlank() }) return plain
    return StudyDraft(mode, fields[0], fields[1])
}
