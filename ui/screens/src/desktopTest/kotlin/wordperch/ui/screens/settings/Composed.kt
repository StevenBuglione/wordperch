package wordperch.ui.screens.settings

import androidx.compose.runtime.AbstractApplier
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Composition
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Recomposer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import kotlin.coroutines.EmptyCoroutineContext

/**
 * What [content] gives when composed once with no interface, for words a composable reads from the string catalogs
 * (#139). The desktop reads Compose resources at once, so the text is ready on the first composition.
 */
internal fun <T> composed(content: @Composable () -> T): T {
    var result: Any? = Unset
    val composition = Composition(NoNodes, Recomposer(EmptyCoroutineContext))
    try {
        composition.setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) { result = content() }
        }
    } finally {
        composition.dispose()
    }
    check(result !== Unset) { "Nothing was composed" }
    @Suppress("UNCHECKED_CAST")
    return result as T
}

private object Unset

private object NoNodes : AbstractApplier<Unit>(Unit) {
    override fun insertTopDown(index: Int, instance: Unit) = Unit
    override fun insertBottomUp(index: Int, instance: Unit) = Unit
    override fun remove(index: Int, count: Int) = Unit
    override fun move(from: Int, to: Int, count: Int) = Unit
    override fun onClear() = Unit
}
