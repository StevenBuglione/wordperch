package wordperch.client

import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import wordperch.study.*
import wordperch.study.providers.*

class PersonalModel(val reader: String, val slot: Int, val title: String, val host: PersonalPassages)

/** The desktop supplies a one-use public key. Only the signed study request may
 * supply text to its approval window. The tab cannot approve on the user's behalf. */
suspend fun WordPerchClient.explainPersonal(
    book: String, note: String, source: StudySource, model: PersonalModel, operation: String,
    onPrepared: (PreparedStudy) -> Unit,
): StudyPage {
    suspend fun command(step: PassageStep, code: String? = null) =
        model.host.perform(PassageCommand(model.reader, model.slot, operation, step, code))
    val initial = intelligence(book = book, expectedReader = model.reader)
    check(initial.personalPassages && !initial.bookPrivate && initial.highlightChoices.isEmpty())
    val ticket = createLink()
    var linked: String? = null
    var complete = false
    try {
        val grant = command(PassageStep.ENROLL, ticket.code)
        val device = confirmLink(LinkConfirmation(ticket.code, requireNotNull(grant.confirmation)))
        check(device.id == grant.device && device.kind == "personal-passage")
        linked = device.id
        check(command(PassageStep.START).device == linked)
        val ready = intelligence(book = book, expectedReader = model.reader)
        check(ready.personalPassages && !ready.bookPrivate && ready.bookRevision == initial.bookRevision)
        val choice = ready.highlightChoices.single()
        check(HighlightTarget.PERSONAL.accepts(choice) && choice.label == model.title)
        return explainOnComputer(book, note, source, choice, operation, onPrepared).also { complete = true }
    } finally {
        if (!complete) withContext(NonCancellable) {
            withTimeoutOrNull(3000) {
                runCatching { command(PassageStep.STOP) }
                runCatching {
                    val id = linked
                    if (id == null) cancelLink(ticket.code)
                    else if (linkedDevices().any { it.id == id && !it.closed }) removeLink(id)
                }
            }
        }
    }
}
