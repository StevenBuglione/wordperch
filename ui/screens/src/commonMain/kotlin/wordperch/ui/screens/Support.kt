package wordperch.ui.screens

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import kotlinx.coroutines.CancellationException
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.client.ApiException

/** A value that is loading, loaded, or failed with a message a reader can act on. */
sealed interface Load<out T> {
    data object Loading : Load<Nothing>
    data class Ready<T>(val value: T) : Load<T>
    /** [unreachable]: the server itself did not answer, as opposed to answering with a problem. */
    data class Failed(
        val message: String, val signedOut: Boolean = false, val unreachable: Boolean = false,
        val profileChanged: Boolean = false,
    ) : Load<Nothing>
}

/** [refresh] loads again while the page keeps showing what it has, for a change made on the page itself. */
class Loaded<T>(val state: Load<T>, val retry: () -> Unit, val refresh: () -> Unit = retry)

@Composable
fun <T> rememberLoad(vararg keys: Any?, block: suspend () -> T): Loaded<T> {
    var attempt by remember(*keys) { mutableIntStateOf(0) }
    var quiet by remember(*keys) { mutableStateOf(false) }
    val state by produceState<Load<T>>(Load.Loading, *keys, attempt) {
        val keep = quiet && value is Load.Ready
        if (!keep) value = Load.Loading
        quiet = false
        value = try {
            Load.Ready(block())
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            // A refresh that fails, such as when the connection drops, leaves what the page already shows in place.
            if (keep) return@produceState
            failure(e)
        }
    }
    return Loaded(state, { attempt++ }, { quiet = true; attempt++ })
}

fun failure(e: Throwable): Load.Failed = when (e) {
    is ApiException -> when (e.code) {
        "checkpoint_reader_changed" -> Load.Failed("Your profile changed. Reopen WordPerch to continue.", profileChanged = true)
        "sign_in_required", "reader_session_expired" -> Load.Failed("Your session ended. Sign in again to keep reading.", signedOut = true)
        "reader_unavailable" -> Load.Failed("Your server's library isn't connected yet. The owner can connect it in the web app.")
        "book_not_found" -> Load.Failed("This book is no longer in your library.")
        "download_denied" -> Load.Failed("Your library account can't open books for reading. Ask the owner to allow downloads.")
        "permission_denied" -> Load.Failed("The server's owner hasn't allowed this for your account. Ask them if you need it.")
        "upstream_key_rejected" -> Load.Failed("Your library key changed. Sign in again with the new key.", signedOut = true)
        "upstream_unavailable", "upstream_contract", "upstream_version" -> Load.Failed("Your server can't reach the library right now. Try again in a moment.")
        // A bare status (http_503) means the server itself is down or restarting, not that something is wrong with the book.
        else -> if (e.code.startsWith("http_") || e.status >= 502) Load.Failed("Your server isn't answering right now. It may be restarting; try again in a moment.")
            else Load.Failed("Something went wrong on your server. Try again.")
    }
    else -> Load.Failed("Check this device's connection and try again.", unreachable = true)
}

/** Covers cached in memory for this run, so scrolling back does not fetch them again. */
class CoverCache(private val limit: Int = 160) {
    private val images = LinkedHashMap<String, ImageBitmap?>()
    fun peek(key: String?) = key?.let(images::get)

    @OptIn(ExperimentalResourceApi::class)
    suspend fun get(key: String, fetch: suspend () -> ByteArray?): ImageBitmap? {
        images[key]?.let { return it }
        val image = runCatching { fetch()?.decodeToImageBitmap() }.getOrNull()
        if (image != null) {
            images[key] = image
            if (images.size > limit) images.remove(images.keys.first())
        }
        return image
    }
}

/** A book's cover once it has loaded, from memory when this run has already fetched it. */
@Composable
fun rememberCover(model: AppModel, bookId: String?): ImageBitmap? {
    val client = model.client
    val image by produceState<ImageBitmap?>(model.covers.peek(bookId), bookId, client) {
        value = model.covers.peek(bookId)
        if (bookId == null || client == null) return@produceState
        value = model.covers.get(bookId) { if (model.isTv) client.displayCover(bookId) else client.cover(bookId) }
    }
    return image
}

/** A cover image that fills its box once it arrives; the kit's typeset cover shows until then. */
@Composable
fun BoxScope.CoverArt(model: AppModel, bookId: String) {
    rememberCover(model, bookId)?.let { Image(it, contentDescription = null, modifier = Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds) }
}

/** A shelf and its destination can coexist during navigation. Each owns its own artwork. */
internal class ScreenArt {
    var book by mutableStateOf<String?>(null)
    var quiet by mutableStateOf(false)
    var owner: Any? = null
}

internal val LocalScreenArt = staticCompositionLocalOf<ScreenArt?> { null }

@Composable
fun Backdrop(model: AppModel, bookId: String?, quiet: Boolean = false) {
    val art = LocalScreenArt.current ?: return
    if (!model.style.value.ambient) return
    DisposableEffect(art, bookId, quiet) {
        val owner = Any()
        art.owner = owner
        art.book = bookId
        art.quiet = quiet
        onDispose {
            if (art.owner === owner) {
                art.owner = null
                art.book = null
            }
        }
    }
}
