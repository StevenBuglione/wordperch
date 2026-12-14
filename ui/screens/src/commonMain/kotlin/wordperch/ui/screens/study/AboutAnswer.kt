package wordperch.ui.screens.study

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.ApiException
import wordperch.study.ModelReceipt
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.Session
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.settings.UNCERTAIN
import wordperch.ui.screens.settings.chargeLabel
import wordperch.ui.screens.settings.outcome
import wordperch.ui.screens.settings.providerLabel
import wordperch.ui.screens.settings.tokensLabel

/**
 * "About this answer": the receipt for the request behind one result. It names the provider and model, and shows
 * tokens and cost when the provider reported them. Reading it, checking again or marking a request not charged never
 * sends anything to a model. Only the reader who asked can open it; a paired TV has no button for it.
 */
@Composable
internal fun AboutAnswer(model: AppModel, operation: String) {
    val c = wp.colors
    val client = model.client ?: return
    val reader = (model.session as? Session.Reader)?.profile?.id ?: return
    val close = { model.aboutAnswer = null }
    val load = rememberLoad(client, operation) {
        try { client.modelReceipt(operation, reader) }
        catch (e: ApiException) { if (e.code == "intelligence_receipt_not_found") null else throw e }
    }
    var shown by remember { mutableStateOf<ModelReceipt?>(null) }
    var busy by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    fun act(work: suspend () -> ModelReceipt) {
        if (busy) return
        busy = true
        scope.launch {
            note = try {
                val after = work()
                shown = after
                if (after.uncertain) "Still unconfirmed. Check with ${after.providerLabel()} before trying again." else null
            } catch (e: CancellationException) { throw e }
            catch (_: Throwable) { "Couldn’t reach your server. Nothing was sent to a model." }
            finally { busy = false }
        }
    }
    // One Back layer: Back, Escape, a scrim tap or a swipe closes it, except while a check is under way.
    WpModal(close, hold = busy) {
        val frame = if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.width(460.dp)
        Box(frame) {
            WpSheet("About this answer", Modifier.fillMaxWidth()) {
                when (val state = load.state) {
                    Load.Loading -> WpSkeleton(Modifier.fillMaxWidth().height(120.dp))
                    is Load.Failed -> {
                        Body("Couldn’t load this answer’s details. ${state.message}")
                        WpButton("Try again", load.retry, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
                    }
                    is Load.Ready -> {
                        val receipt = shown ?: state.value
                        if (receipt == null) Body("There’s no record for this answer. It may have been saved from an earlier request, so nothing new was sent.")
                        else Receipt(receipt, busy, note,
                            check = { act { client.modelReceipt(operation, reader) } },
                            resolve = { notCharged -> act { client.resolveReceipt(operation, notCharged, reader) } })
                    }
                }
                WpButton("Done", close, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !busy)
            }
        }
    }
}

@Composable
private fun Receipt(r: ModelReceipt, busy: Boolean, note: String?, check: () -> Unit, resolve: (Boolean) -> Unit) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Fact("Provider", r.providerLabel())
        Fact("Model", r.model)
        r.requestedModel?.let { Body("The provider answered with ${r.model}. You chose $it.") }
        Fact("Tokens", r.tokensLabel() ?: "Not reported")
        Fact("Cost", r.chargeLabel())
        Fact("Result", r.outcome())
    }
    if (r.uncertain) {
        Body(UNCERTAIN)
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpButton(if (busy) "Checking…" else "Check again", check, Modifier.fillMaxWidth(), enabled = !busy)
            WpButton("Mark as not charged", { resolve(true) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !busy)
        }
    } else if (r.resolution == "not_charged") {
        WpButton("Undo “not charged”", { resolve(false) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !busy)
    }
    note?.let { Body(it) }
    Body("This record keeps no question, passage or answer, and only you can see it.", quiet = true)
}

@Composable
private fun Fact(label: String, value: String) {
    val c = wp.colors
    Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalAlignment = Alignment.Top) {
        WpText(label, 15f, c.text2, Modifier.width(88.dp))
        WpText(value, 15f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium, lineHeight = 1.32f)
    }
}

@Composable
private fun Body(text: String, quiet: Boolean = false) {
    val c = wp.colors
    WpText(text, if (quiet) 13f else 15f, if (quiet) c.text3 else c.text2, Modifier.fillMaxWidth(), lineHeight = 1.4f)
}
