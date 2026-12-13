package wordperch.ui.screens

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect

/**
 * Keeps the screen on while [on]: Focus, Listen and narration play on without the reader touching anything, so the
 * device would otherwise dim, sleep or start a TV screensaver in the middle of a chapter. Paused, the device's own
 * timeout applies again.
 */
@Composable
internal fun KeepAwake(model: AppModel, on: Boolean) {
    if (!on) return
    DisposableEffect(model) {
        model.holdAwake(true)
        onDispose { model.holdAwake(false) }
    }
}
