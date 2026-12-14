package wordperch.ui.kit

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import org.jetbrains.compose.resources.stringResource
import wordperch.ui.kit.resources.Res
import wordperch.ui.kit.resources.kit_approval_match
import wordperch.ui.kit.resources.kit_approval_explain_title
import wordperch.ui.kit.resources.kit_approval_practice_title
import wordperch.ui.kit.resources.kit_approval_openai_plan
import wordperch.ui.kit.resources.kit_approval_local_free
import wordperch.ui.kit.resources.kit_approval_openai_note
import wordperch.ui.kit.resources.kit_approval_local_note
import wordperch.ui.kit.resources.kit_approval_target_note
import wordperch.ui.kit.resources.kit_approval_private_note
import wordperch.ui.kit.resources.kit_approval_account
import wordperch.ui.kit.resources.kit_approval_account_note
import wordperch.ui.kit.resources.kit_cancel
import wordperch.ui.kit.resources.kit_allow_once

/** Lives only in the standalone review window. Closing or timing out never grants permission. */
@Composable
fun PassageApproval(
    label: String, text: String, real: Boolean, target: String = "", account: Int? = null,
    ready: () -> Unit = {}, decide: (Boolean) -> Unit,
) {
    val c = wp.colors
    val cancel = remember { FocusRequester() }
    val input = LocalInputModeManager.current
    BoxWithConstraints(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(c.raised, c.canvas))),
        contentAlignment = Alignment.Center) {
        val small = maxHeight < 540.dp
        val wide = small && maxWidth >= 680.dp
        Column(Modifier.widthIn(max = if (wide) 760.dp else 508.dp).fillMaxWidth()
            .heightIn(max = maxHeight).padding(if (small) 16.dp else 24.dp),
            verticalArrangement = Arrangement.spacedBy(if (small) 10.dp else 16.dp)) {
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(if (small) 10.dp else 18.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpIconView(WpIcons.shieldCheck, 19f, c.position)
                    WpText("WordPerch Personal", 15f, c.position, weight = FontWeight.SemiBold) // i18n-ignore: product name
                }
                WpText(if (target.isNotEmpty()) stringResource(Res.string.kit_approval_match, target)
                    else stringResource(if (real) Res.string.kit_approval_explain_title else Res.string.kit_approval_practice_title), 27f, c.text1,
                    Modifier.semantics { heading() }, weight = FontWeight.Bold, lineHeight = 1.12f)
                if (account == null) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(c.control)
                    .padding(if (wide) 13.dp else 18.dp),
                    verticalArrangement = Arrangement.spacedBy(if (wide) 8.dp else 13.dp)) {
                    WpText("“$text”", 23f, c.text1, book = true, lineHeight = 1.32f)
                    Spacer(Modifier.fillMaxWidth().height(1.dp).background(c.text1.copy(alpha = .11f)))
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpIconView(if (real) ProviderIcons.openai else WpIcons.bookOpen, 25f, c.text1)
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText(label, 17f, c.text1, weight = FontWeight.SemiBold)
                            WpText(stringResource(if (real) Res.string.kit_approval_openai_plan else Res.string.kit_approval_local_free), 14f, c.text2)
                        }
                    }
                }
                if (account == null) WpText(stringResource(if (real) Res.string.kit_approval_openai_note else Res.string.kit_approval_local_note),
                    15f, c.text2, lineHeight = 1.4f)
                else WpText("“$text”", if (small) 19f else 23f, c.text1, book = true, lineHeight = 1.32f)
                if (account == null) WpText(stringResource(if (target.isNotEmpty()) Res.string.kit_approval_target_note
                    else Res.string.kit_approval_private_note), 14f, c.text2, lineHeight = 1.38f)
            }
            if (account != null) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(c.control)
                .padding(if (small) 13.dp else 18.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpIconView(ProviderIcons.openai, 25f, c.text1)
                    WpText(stringResource(Res.string.kit_approval_account, label, account), 17f, c.text1, weight = FontWeight.SemiBold)
                }
                WpText(stringResource(Res.string.kit_approval_account_note),
                    15f, c.text2, lineHeight = 1.34f)
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton(stringResource(Res.string.kit_cancel), { decide(false) }, Modifier.weight(1f).focusRequester(cancel),
                    kind = ButtonKind.SECONDARY, compact = true)
                WpButton(stringResource(Res.string.kit_allow_once), { decide(true) }, Modifier.weight(1.2f), compact = true)
                // BoxWithConstraints subcomposes this row after the outer layout.
                LaunchedEffect(Unit) {
                    if (account != null) input.requestInputMode(InputMode.Keyboard)
                    cancel.requestFocus()
                    ready()
                }
            }
        }
    }
}
