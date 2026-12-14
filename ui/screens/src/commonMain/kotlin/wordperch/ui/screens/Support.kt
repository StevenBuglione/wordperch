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
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.app_available_offline
import wordperch.ui.screens.resources.app_comic_archive
import wordperch.ui.screens.resources.app_comic_archive_title
import wordperch.ui.screens.resources.app_comic_invalid
import wordperch.ui.screens.resources.app_comic_invalid_title
import wordperch.ui.screens.resources.app_comic_too_large
import wordperch.ui.screens.resources.app_comic_too_large_title
import wordperch.ui.screens.resources.app_failed_book_not_found
import wordperch.ui.screens.resources.app_failed_download_denied
import wordperch.ui.screens.resources.app_failed_invalid_question
import wordperch.ui.screens.resources.app_failed_key_rejected
import wordperch.ui.screens.resources.app_failed_library_not_connected
import wordperch.ui.screens.resources.app_failed_library_unreachable
import wordperch.ui.screens.resources.app_failed_model_access
import wordperch.ui.screens.resources.app_failed_model_approval
import wordperch.ui.screens.resources.app_failed_model_busy
import wordperch.ui.screens.resources.app_failed_model_unavailable
import wordperch.ui.screens.resources.app_failed_offline
import wordperch.ui.screens.resources.app_failed_permission_denied
import wordperch.ui.screens.resources.app_failed_profile_changed
import wordperch.ui.screens.resources.app_failed_read_first
import wordperch.ui.screens.resources.app_failed_server_down
import wordperch.ui.screens.resources.app_failed_server_error
import wordperch.ui.screens.resources.app_failed_session_ended
import wordperch.ui.screens.resources.app_failed_settings_changed
import wordperch.ui.screens.resources.app_failed_source_changed
import wordperch.ui.screens.resources.app_pdf_invalid
import wordperch.ui.screens.resources.app_pdf_invalid_title
import wordperch.ui.screens.resources.app_pdf_locked
import wordperch.ui.screens.resources.app_pdf_locked_title
import wordperch.ui.screens.resources.app_pdf_too_long
import wordperch.ui.screens.resources.app_pdf_too_long_title
import wordperch.ui.screens.resources.app_ebook_drm
import wordperch.ui.screens.resources.app_ebook_drm_title
import wordperch.ui.screens.resources.app_invalid_fb2
import wordperch.ui.screens.resources.app_invalid_fb2_title
import wordperch.ui.screens.resources.app_kindle_book
import wordperch.ui.screens.resources.app_kindle_book_title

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
        tr(Res.string.app_pdf_locked),
        book = BookProblem(tr(Res.string.app_pdf_locked_title)))
    "invalid_pdf" -> Load.Failed(tr(Res.string.app_pdf_invalid), book = BookProblem(tr(Res.string.app_pdf_invalid_title)))
    "pdf_text_limit" -> Load.Failed(tr(Res.string.app_pdf_too_long), book = BookProblem(tr(Res.string.app_pdf_too_long_title)))
    "invalid_comic" -> Load.Failed(tr(Res.string.app_comic_invalid), book = BookProblem(tr(Res.string.app_comic_invalid_title)))
    "comic_page_limit" -> Load.Failed(tr(Res.string.app_comic_too_large), book = BookProblem(tr(Res.string.app_comic_too_large_title)))
    "unsupported_comic_archive" -> Load.Failed(
        tr(Res.string.app_comic_archive),
        book = BookProblem(tr(Res.string.app_comic_archive_title)))
    "unsupported_kindle_book" -> Load.Failed(tr(Res.string.app_kindle_book), book = BookProblem(tr(Res.string.app_kindle_book_title)))
    "unsupported_ebook_drm" -> Load.Failed(tr(Res.string.app_ebook_drm), book = BookProblem(tr(Res.string.app_ebook_drm_title)))
    "invalid_fb2" -> Load.Failed(tr(Res.string.app_invalid_fb2), book = BookProblem(tr(Res.string.app_invalid_fb2_title)))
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
        "checkpoint_reader_changed" -> Load.Failed(tr(Res.string.app_failed_profile_changed), profileChanged = true)
        "sign_in_required", "reader_session_expired" -> Load.Failed(tr(Res.string.app_failed_session_ended), signedOut = true)
        "reader_unavailable" -> Load.Failed(tr(Res.string.app_failed_library_not_connected))
        "book_not_found" -> Load.Failed(tr(Res.string.app_failed_book_not_found))
        "download_denied" -> Load.Failed(tr(Res.string.app_failed_download_denied))
        "unsupported_pdf_encryption", "invalid_pdf", "pdf_text_limit", "invalid_comic", "comic_page_limit", "unsupported_comic_archive",
        "unsupported_kindle_book", "unsupported_ebook_drm", "invalid_fb2" -> bookProblem(e.code)!!
        "permission_denied" -> Load.Failed(tr(Res.string.app_failed_permission_denied))
        "intelligence_limit_daily", "intelligence_limit_monthly", "intelligence_limit_spend", "remote_provider_consent_required" -> Load.Failed(wordperch.ui.screens.settings.limitMessage(e.code)!!)
        "upstream_key_rejected" -> Load.Failed(tr(Res.string.app_failed_key_rejected), signedOut = true)
        "upstream_unavailable", "upstream_contract", "upstream_version" -> Load.Failed(tr(Res.string.app_failed_library_unreachable))
        // Intelligence (#31): say what happened and what to do, in the reader's words, on every screen that asks.
        "local_provider_busy", "shared_writer_busy" -> Load.Failed(tr(Res.string.app_failed_model_busy))
        "provider_unavailable", "provider_not_found", "ai_provider_not_found", "local_provider_unavailable" ->
            Load.Failed(tr(Res.string.app_failed_model_unavailable))
        "provider_grant_required" -> Load.Failed(tr(Res.string.app_failed_model_access))
        "remote_provider_consent_required", "intelligence_confirmation_required" ->
            Load.Failed(tr(Res.string.app_failed_model_approval))
        "intelligence_conflict" -> Load.Failed(tr(Res.string.app_failed_settings_changed))
        "intelligence_account_required", "openrouter_signed_out", "openrouter_credit", "openrouter_account", "openrouter_quota",
        "openrouter_free_busy", "openrouter_free_consent_required", "openrouter_spend_limits_required", "openrouter_unavailable", "openrouter_failed", "openrouter_outcome_unknown" ->
            Load.Failed(wordperch.ui.screens.settings.accountMessage(e.code)!!)
        "reading_place_required", "study_prompt_needs_reading" -> Load.Failed(tr(Res.string.app_failed_read_first))
        "invalid_question" -> Load.Failed(tr(Res.string.app_failed_invalid_question))
        "source_changed", "source_changed_reselect" -> Load.Failed(tr(Res.string.app_failed_source_changed))
        // A bare status (http_503) means the server itself is down or restarting, not that something is wrong with the book.
        else -> if (e.code.startsWith("http_") || e.status >= 502) Load.Failed(tr(Res.string.app_failed_server_down))
            else Load.Failed(tr(Res.string.app_failed_server_error))
    }
    else -> Load.Failed(tr(Res.string.app_failed_offline), unreachable = true)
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
        val offline = stringResource(Res.string.app_available_offline)
        Box(Modifier.align(Alignment.BottomEnd).padding(6.dp).size(badge).clip(CircleShape)
            .background(wp.colors.canvas.copy(alpha = 0.78f)).semantics { contentDescription = offline },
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
