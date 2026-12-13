package wordperch.ui.screens.study

/** OpenUI Entry forms use a closed set of native field bindings. Names, actions, validation,
 * IME handling and accessibility remain native. A stale or unknown form cannot replace the editor. */
internal enum class StudyField(val label: String) {
    Thought("Write a thought or add a #tag"), Idea("What stood out?"), Reason("Why does it matter?"),
    Question("What do you want to remember?"), Answer("Write the answer"), Tags("Tags"),
}

internal enum class StudyForm(val key: String, val label: String, val marker: String?) {
    Note("note", "Note", null), Reflection("reflection", "Reflection", "#reflection"), Card("card", "Flashcard", "#flashcard"),
}

internal val studyMarkers = StudyForm.entries.mapNotNull { it.marker?.removePrefix("#") }.toSet()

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
internal data class StudyDraft(val mode: StudyForm, val front: String, val back: String = "") {
    val body: String get() {
        val marker = mode.marker ?: return front
        // Use a Markdown divider for a multi-paragraph prompt, where a blank line is ambiguous.
        val divider = if ("\n\n" in front.trim()) "\n\n---\n\n" else "\n\n"
        return front.trim() + divider + back.trim() + "\n\n" + marker
    }
    val complete: Boolean get() = mode == StudyForm.Note || (front.isNotBlank() && back.isNotBlank())
}

internal fun studyDraft(body: String): StudyDraft {
    val plain = StudyDraft(StudyForm.Note, body)
    val mode = StudyForm.entries.firstOrNull { it.marker != null && body.endsWith("\n\n" + it.marker) } ?: return plain
    val text = body.substringBeforeLast("\n\n")
    val fields = text.split(if ("\n\n---\n\n" in text) "\n\n---\n\n" else "\n\n", limit = 2)
    if (fields.size != 2 || fields.any { it.isBlank() }) return plain
    return StudyDraft(mode, fields[0], fields[1])
}
