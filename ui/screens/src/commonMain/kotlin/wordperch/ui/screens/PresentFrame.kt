package wordperch.ui.screens

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent

/** WebKit can leave an unanimated canvas one frame behind its accessibility tree.
 * Invalidate only drawing once on the following frame, without motion or a timer. */
@Composable
internal fun Modifier.presentOnChange(vararg keys: Any?): Modifier {
    val paint = remember { mutableIntStateOf(0) }
    LaunchedEffect(*keys) {
        withFrameNanos { }
        paint.intValue++
    }
    return drawWithContent {
        paint.intValue
        drawContent()
    }
}
