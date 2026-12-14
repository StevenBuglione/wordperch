package wordperch.ui.screens

import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.wp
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
        /** Something about the book's file itself, such as a locked PDF (#124): shown under this title, with no "Try again". */
        val book: BookProblem? = null,
    ) : Load<Nothing>
}

/** Why a book can't be read, whatever device opens it: trying again doesn't change the file. */
data class BookProblem(val title: String)

/** The PDF (#124), comic (#125) and other ebook (#126) refusals from preparing a book, or null for anything else. */
internal fun bookProblem(code: String): Load.Failed? = when (code) {
    "unsupported_pdf_encryption" -> Load.Failed(
        "WordPerch can't open a PDF that needs a password. A copy without the password in your library will open.",
        book = BookProblem("This PDF is locked"))
    "invalid_pdf" -> Load.Failed("The file is damaged or isn't a complete PDF.", book = BookProblem("This PDF can't be opened"))
    "pdf_text_limit" -> Load.Failed("WordPerch reads PDFs of up to 5,000 pages.", book = BookProblem("This PDF is too long to read here"))
    "invalid_comic" -> Load.Failed("The file is damaged, or it has no pages WordPerch can show.", book = BookProblem("This comic can't be opened"))
    "comic_page_limit" -> Load.Failed("WordPerch reads comics of up to 2,000 pages, each up to 64 MB.", book = BookProblem("This comic is too large to read here"))
    "unsupported_comic_archive" -> Load.Failed(
        "WordPerch reads CBR files made with RAR 4 or earlier, without a password. A CBZ copy of it in your library will open.",
        book = BookProblem("This comic's archive can't be read"))
    "unsupported_kindle_book" -> Load.Failed(
        "WordPerch doesn't read MOBI or AZW3 files yet. An EPUB copy of it in your library will open.",
        book = BookProblem("Kindle books can't be read here yet"))
    "unsupported_ebook_drm" -> Load.Failed(
        "This file is copy-protected (DRM), so only the app it was bought for can open it. A copy without DRM in your library will open.",
        book = BookProblem("This book is copy-protected"))
    "invalid_fb2" -> Load.Failed("The file is damaged or isn't a complete FictionBook (FB2).", book = BookProblem("This FB2 book can't be opened"))
    else -> null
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
        "unsupported_pdf_encryption", "invalid_pdf", "pdf_text_limit", "invalid_comic", "comic_page_limit", "unsupported_comic_archive",
        "unsupported_kindle_book", "unsupported_ebook_drm", "invalid_fb2" -> bookProblem(e.code)!!
        "permission_denied" -> Load.Failed("The server's owner hasn't allowed this for your account. Ask them if you need it.")
        "intelligence_limit_daily", "intelligence_limit_monthly", "intelligence_limit_spend", "remote_provider_consent_required" -> Load.Failed(wordperch.ui.screens.settings.limitMessage(e.code)!!)
        "upstream_key_rejected" -> Load.Failed("Your library key changed. Sign in again with the new key.", signedOut = true)
        "upstream_unavailable", "upstream_contract", "upstream_version" -> Load.Failed("Your server can't reach the library right now. Try again in a moment.")
        // Intelligence (#31): say what happened and what to do, in the reader's words, on every screen that asks.
        "local_provider_busy", "shared_writer_busy" -> Load.Failed("Your server's reading model is busy with another request. Try again in a moment.")
        "provider_unavailable", "provider_not_found", "ai_provider_not_found", "local_provider_unavailable" ->
            Load.Failed("The reading model on your server isn't available right now. Try again later, or ask the server's owner.")
        "provider_grant_required" -> Load.Failed("You no longer have access to this model. Choose another in Settings, Intelligence.")
        "remote_provider_consent_required", "intelligence_confirmation_required" ->
            Load.Failed("This model needs your approval before it can read your passages. You can approve it in Settings, Intelligence.")
        "intelligence_conflict" -> Load.Failed("Your reading or model settings changed. Try again to use the latest ones.")
        "intelligence_account_required", "openrouter_signed_out", "openrouter_credit", "openrouter_account", "openrouter_quota",
        "openrouter_free_busy", "openrouter_free_consent_required", "openrouter_spend_limits_required", "openrouter_unavailable", "openrouter_failed", "openrouter_outcome_unknown" ->
            Load.Failed(wordperch.ui.screens.settings.accountMessage(e.code)!!)
        "reading_place_required", "study_prompt_needs_reading" -> Load.Failed("Read a little of this book in WordPerch first. Answers only use the pages you've read.")
        "invalid_question" -> Load.Failed("WordPerch couldn't use that question. Try asking it another way.")
        "source_changed", "source_changed_reselect" -> Load.Failed("This book's file changed on your server. Open the book again to continue.")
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

/**
 * A cover image that fills its box once it arrives; the kit's typeset cover shows until then. A book kept on this
 * device carries a quiet mark in its corner, on covers large enough to hold one (#93).
 */
@Composable
fun BoxScope.CoverArt(model: AppModel, bookId: String) {
    val art = rememberCover(model, bookId)
    // Artwork that arrives after its cover is on screen fades in over the typeset stand-in rather than popping (#75).
    val late = remember(bookId) { art == null }
    if (art != null) {
        val shown = remember(bookId) { androidx.compose.animation.core.Animatable(if (late) 0f else 1f) }
        androidx.compose.runtime.LaunchedEffect(art) { shown.animateTo(1f, androidx.compose.animation.core.tween(wordperch.ui.tokens.Motion.FADE)) }
        Image(art, contentDescription = null, modifier = Modifier.fillMaxSize().graphicsLayer { alpha = shown.value }, contentScale = ContentScale.FillBounds)
    }
    // A TV keeps no books of its own.
    if (!model.isTv && model.saved.has(bookId)) androidx.compose.foundation.layout.BoxWithConstraints(Modifier.matchParentSize()) {
        if (maxWidth < 72.dp) return@BoxWithConstraints
        val badge = if (maxWidth >= 160.dp) 26.dp else 20.dp
        Box(Modifier.align(Alignment.BottomEnd).padding(6.dp).size(badge).clip(CircleShape)
            .background(wp.colors.canvas.copy(alpha = 0.78f)).semantics { contentDescription = "Available offline" },
            contentAlignment = Alignment.Center) {
            wordperch.ui.kit.WpIconView(wordperch.ui.kit.WpIcons.download, if (badge > 20.dp) 14f else 11f, wp.colors.text1)
        }
    }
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
