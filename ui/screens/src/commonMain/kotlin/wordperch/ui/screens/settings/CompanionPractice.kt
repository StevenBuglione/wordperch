package wordperch.ui.screens.settings

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.*
import wordperch.client.WordPerchClient
import wordperch.study.CompanionHandoff
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.study.StudyMotion

internal const val companionPassage = "Mara left the old iron key with Jory by the river."

/** One foreground request in one reader or paired display session. Never restored or auto-started. */
@Composable
internal fun CompanionPractice(model: AppModel, client: WordPerchClient, display: Boolean, close: () -> Unit) {
    var operation by remember { mutableStateOf<String?>(null) }
    var response by remember { mutableStateOf<CompanionHandoff?>(null) }
    var ended by remember { mutableStateOf(false) }
    LaunchedEffect(operation) {
        val id = operation ?: return@LaunchedEffect
        var terminal = false
        try {
            withTimeoutOrNull(95_000L) {
                var update = client.requestCompanion(display, id)
                while (operation == id) {
                    check(update.operation == id && update.target == (if (display) "TV" else "Reader") &&
                        update.code.matches(Regex("[0-9]{6}")) && (response == null || response?.code == update.code))
                    response = update
                    if (update.status !in setOf("waiting", "pending", "claimed")) {
                        terminal = true
                        ended = true
                        break
                    }
                    delay(1800)
                    update = client.companionStatus(display, id)
                }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            // Never retry a mutation after losing the response.
        } finally {
            if (!terminal) {
                if (operation == id) {
                    response = null
                    ended = true
                }
                withContext(NonCancellable) {
                    withTimeoutOrNull(3000) { runCatching { client.stopCompanion(display, id) } }
                }
            }
        }
    }
    val tv = wp.isTv
    val colors = wp.colors
    val result = response
    val waiting = operation != null && !ended
    val answer = result?.answer?.takeIf { result.status == "completed" }
    val caption = when {
        operation == null -> "Ask for a free sample explanation. No account, book text or credits are used."
        ended && answer != null -> "Practice explanation"
        ended -> when (result?.status) {
            "declined" -> "Declined on your computer."
            "cancelled" -> "Request cancelled."
            "expired" -> "This code expired."
            else -> "Couldn’t finish the sample. Check your computer and reopen Intelligence."
        }
        result == null -> "Contacting your computer…"
        result.status == "claimed" -> "Preparing your sample…"
        else -> "Match this code in WordPerch Personal on your computer within 90 seconds."
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = if (tv) 22.dp else 16.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
        StudyMotion(model, result?.status ?: caption) {
            Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (waiting && result != null && result.status != "claimed") {
                    WpText("${result.target} ${result.code}", if (tv) 44f else 30f, colors.position,
                        Modifier.clearAndSetSemantics {
                            contentDescription = "${result.target} code ${result.code.toList().joinToString(" ")}"
                        }, weight = FontWeight.SemiBold)
                }
                WpText(caption, if (tv) 23f else 15f, colors.text2, lineHeight = 1.35f)
                if (operation == null || answer != null) WpText(answer ?: "“$companionPassage”",
                    if (tv) 32f else 21f, colors.text1, book = true, lineHeight = 1.32f)
            }
        }
        val label = when {
            ended -> "Done"
            waiting -> "Cancel request"
            else -> "Request sample"
        }
        WpButton(label, {
            when {
                ended || operation != null -> { operation = null; response = null; close() }
                else -> operation = operationUuid()
            }
        }, Modifier.fillMaxWidth(), kind = if (waiting) ButtonKind.SECONDARY else ButtonKind.PRIMARY)
    }
}
