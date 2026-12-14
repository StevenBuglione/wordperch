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
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.options_companion_answer_title
import wordperch.ui.screens.resources.options_companion_cancel
import wordperch.ui.screens.resources.options_companion_cancelled
import wordperch.ui.screens.resources.options_companion_contacting
import wordperch.ui.screens.resources.options_companion_declined
import wordperch.ui.screens.resources.options_companion_expired
import wordperch.ui.screens.resources.options_companion_failed
import wordperch.ui.screens.resources.options_companion_intro
import wordperch.ui.screens.resources.options_companion_match
import wordperch.ui.screens.resources.options_companion_quoted
import wordperch.ui.screens.resources.options_companion_request
import wordperch.ui.screens.resources.options_companion_shown_reader
import wordperch.ui.screens.resources.options_companion_shown_tv
import wordperch.ui.screens.resources.options_companion_spoken_reader
import wordperch.ui.screens.resources.options_companion_spoken_tv
import wordperch.ui.screens.resources.options_preparing_sample

/** The fictional passage WordPerch Personal explains in practice. It stays as it is in every language. */
internal const val companionPassage = "Mara left the old iron key with Jory by the river." // i18n-ignore: a fixed sample passage, not interface text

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
    val caption = stringResource(when {
        operation == null -> Res.string.options_companion_intro
        ended && answer != null -> Res.string.options_companion_answer_title
        ended -> when (result?.status) {
            "declined" -> Res.string.options_companion_declined
            "cancelled" -> Res.string.options_companion_cancelled
            "expired" -> Res.string.options_companion_expired
            else -> Res.string.options_companion_failed
        }
        result == null -> Res.string.options_companion_contacting
        result.status == "claimed" -> Res.string.options_preparing_sample
        else -> Res.string.options_companion_match
    })
    Column(Modifier.fillMaxWidth().padding(horizontal = if (tv) 22.dp else 16.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
        StudyMotion(model, result?.status ?: caption) {
            Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (waiting && result != null && result.status != "claimed") {
                    // The target is "TV" or "Reader", checked above.
                    val tvCode = result.target == "TV"
                    val spoken = stringResource(if (tvCode) Res.string.options_companion_spoken_tv else Res.string.options_companion_spoken_reader,
                        result.code.toList().joinToString(" "))
                    WpText(stringResource(if (tvCode) Res.string.options_companion_shown_tv else Res.string.options_companion_shown_reader, result.code),
                        if (tv) 44f else 30f, colors.position,
                        Modifier.clearAndSetSemantics { contentDescription = spoken }, weight = FontWeight.SemiBold)
                }
                WpText(caption, if (tv) 23f else 15f, colors.text2, lineHeight = 1.35f)
                if (operation == null || answer != null) WpText(answer ?: stringResource(Res.string.options_companion_quoted, companionPassage),
                    if (tv) 32f else 21f, colors.text1, book = true, lineHeight = 1.32f)
            }
        }
        val label = stringResource(when {
            ended -> Res.string.common_done
            waiting -> Res.string.options_companion_cancel
            else -> Res.string.options_companion_request
        })
        WpButton(label, {
            when {
                ended || operation != null -> { operation = null; response = null; close() }
                else -> operation = operationUuid()
            }
        }, Modifier.fillMaxWidth(), kind = if (waiting) ButtonKind.SECONDARY else ButtonKind.PRIMARY)
    }
}
