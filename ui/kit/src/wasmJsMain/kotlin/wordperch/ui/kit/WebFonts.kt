package wordperch.ui.kit

import androidx.compose.runtime.Composable
import androidx.compose.ui.text.font.FontWeight
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.preloadFont
import wordperch.ui.kit.resources.Res
import wordperch.ui.kit.resources.inter
import wordperch.ui.kit.resources.newsreader

/**
 * In a browser the kit's two typefaces arrive over the network. True once both are loaded, so the
 * first frame is set in Inter and Newsreader rather than a fallback that then jumps.
 */
@OptIn(ExperimentalResourceApi::class)
@Composable
fun rememberKitFontsLoaded(): Boolean {
    val ui = listOf(FontWeight.Normal, FontWeight.Medium, FontWeight.SemiBold, FontWeight.Bold).map { preloadFont(Res.font.inter, it) }
    val book = listOf(FontWeight.Normal, FontWeight.Medium, FontWeight.SemiBold).map { preloadFont(Res.font.newsreader, it) }
    return (ui + book).all { it.value != null }
}
