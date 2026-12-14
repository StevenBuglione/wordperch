package wordperch.ui.screens.setup

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Problem
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.setup_check_again
import wordperch.ui.screens.resources.setup_checking
import wordperch.ui.screens.resources.setup_connect_body
import wordperch.ui.screens.resources.setup_connect_title
import wordperch.ui.screens.resources.setup_connecting
import wordperch.ui.screens.resources.setup_continue
import wordperch.ui.screens.resources.setup_finish_web_body
import wordperch.ui.screens.resources.setup_finish_web_body_tv
import wordperch.ui.screens.resources.setup_finish_web_not_yet
import wordperch.ui.screens.resources.setup_finish_web_qr
import wordperch.ui.screens.resources.setup_finish_web_title
import wordperch.ui.screens.resources.setup_use_another_address
import wordperch.ui.screens.i18n.stringResource

/** A centered, scrollable column for the first-run steps. */
@Composable
private fun Step(title: String, body: String, content: @Composable () -> Unit) {
    val s = wp.sizes
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = s.spaceMarginX.dp, vertical = s.spaceMarginY.dp), contentAlignment = Alignment.Center) {
        Column(
            Modifier.widthIn(max = if (wp.isTv) 900.dp else 520.dp).fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(s.spaceGapStack.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            WpIconView(WpIcons.bookOpen, if (wp.isTv) 56f else 40f, wp.colors.text2)
            WpText(title, s.typePageTitleSize, wp.colors.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold, align = TextAlign.Center)
            WpText(body, s.typeBodySize, wp.colors.text3, align = TextAlign.Center)
            content()
        }
    }
}

@Composable
private fun Problem(message: String?) {
    if (message != null) {
        WpText(message, wp.sizes.typeSmallSize, wp.colors.error, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, align = TextAlign.Center)
    }
}

@Composable
fun ConnectScreen(model: AppModel) {
    val address = rememberTextFieldState(model.server.orEmpty())
    var problem by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val focus = remember { FocusRequester() }
    val go = {
        if (!busy) scope.launch {
            busy = true
            problem = model.connect(address.text.toString())
            busy = false
        }
    }
    Step(stringResource(Res.string.setup_connect_title), stringResource(Res.string.setup_connect_body)) {
        WpField(address, "books.example.com", Modifier.fillMaxWidth().focusRequester(focus), icon = WpIcons.server, keyboard = KeyboardType.Uri, onDone = { go() })
        Problem(problem)
        WpButton(stringResource(if (busy) Res.string.setup_connecting else Res.string.setup_continue), { go() }, Modifier.fillMaxWidth(), enabled = !busy)
    }
    // On a phone the keyboard opens ready to type; on TV the remote reaches the field first.
    LaunchedEffect(Unit) { if (!model.isTv) focus.requestFocus() }
}

/**
 * A device reached a server that isn't set up yet (#76). Setup happens in a browser, never from a phone or TV: this
 * says where, with a code a phone can scan, and checks again once the owner is done.
 */
@Composable
fun FinishOnWebScreen(model: AppModel, address: String) {
    var problem by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val setup = "$address/reader/#/setup"
    Step(stringResource(Res.string.setup_finish_web_title),
        stringResource(if (model.isTv) Res.string.setup_finish_web_body_tv else Res.string.setup_finish_web_body)) {
        QrCard(setup, stringResource(Res.string.setup_finish_web_qr), if (model.isTv) 220.dp else 168.dp)
        WpText(setup, wp.sizes.typeBodySize, wp.colors.text1, weight = FontWeight.SemiBold, align = TextAlign.Center)
        Problem(problem)
        WpButton(stringResource(if (busy) Res.string.setup_checking else Res.string.setup_check_again), {
            if (!busy) scope.launch {
                busy = true
                // Connects as soon as setup is done; until then, says so.
                problem = model.connect(address) ?: if (model.stack.lastOrNull() is wordperch.ui.screens.Route.FinishOnWeb) tr(Res.string.setup_finish_web_not_yet) else null
                busy = false
            }
        }, Modifier.fillMaxWidth(), enabled = !busy)
        WpButton(stringResource(Res.string.setup_use_another_address), { model.reset(wordperch.ui.screens.Route.Connect) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
    }
}
