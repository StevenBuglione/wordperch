package wordperch.ui.screens.notebook

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberAmbient
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Shared
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.notes_chapter
import wordperch.ui.screens.resources.notes_quote_style_cover
import wordperch.ui.screens.resources.notes_quote_style_night
import wordperch.ui.screens.resources.notes_quote_style_paper
import wordperch.ui.screens.resources.notes_quote_text
import wordperch.ui.screens.resources.notes_quoted
import wordperch.ui.screens.resources.notes_share_card
import wordperch.ui.screens.resources.notes_share_image
import wordperch.ui.screens.resources.notes_share_picture_copied
import wordperch.ui.screens.resources.notes_share_picture_failed
import wordperch.ui.screens.resources.notes_share_quote_copied
import wordperch.ui.screens.resources.notes_share_text
import wordperch.ui.screens.resources.notes_share_title
import wordperch.ui.screens.resources.notes_share_unavailable
import wordperch.ui.screens.rememberCover

/** The looks a shared quote can take (F-18). */
enum class QuoteStyle(private val named: StringResource) {
    COVER(Res.string.notes_quote_style_cover), NIGHT(Res.string.notes_quote_style_night), PAPER(Res.string.notes_quote_style_paper);

    /** The look's name in the interface's language; [name] is what's kept. */
    val label: String get() = tr(named)
}

/** A quote to share: the words as the reader marked them, and where they're from. */
class SharedQuote(val words: String, val title: String, val author: String?, val chapter: Int?) {
    /** The quote as text, for Share text and for apps that take no image. */
    val text: String get() = tr(Res.string.notes_quote_text, words,
        listOfNotNull(title, author, chapter?.let { tr(Res.string.notes_chapter, it) }).joinToString(", "))
}

/**
 * The card: the quote, the book's title and author, and a small WordPerch mark. It is drawn on the device from the
 * highlight each time, so no quote is ever stored as an image.
 */
@Composable
fun QuoteCard(quote: SharedQuote, style: QuoteStyle, cover: ImageBitmap?, modifier: Modifier = Modifier) {
    val tint = rememberAmbient(cover)?.tint
    val (back, ink, quiet) = when (style) {
        QuoteStyle.PAPER -> Triple(Brush.linearGradient(listOf(Color(0xFFF4F1EA), Color(0xFFEDE8DD))), Color(0xFF1D1B17), Color(0xFF6B655A))
        QuoteStyle.NIGHT -> Triple(Brush.linearGradient(listOf(Color(0xFF141416), Color(0xFF0A0A0B))), Color(0xFFE8E6E3), Color(0xFF9A9AA0))
        QuoteStyle.COVER -> {
            val base = tint ?: Color(0xFF2C2C30)
            Triple(Brush.verticalGradient(listOf(lerp(base, Color.Black, 0.25f), lerp(base, Color.Black, 0.7f))), Color.White, Color(0xFFD8D8DC))
        }
    }
    // Long passages get smaller type so the card holds them; past that they are cut at a word.
    val words = quote.words.trim().let { if (it.length <= 420) it else it.take(420).substringBeforeLast(' ') + "…" }
    val size = when { words.length < 120 -> 26f; words.length < 240 -> 21f; else -> 17f }
    Column(
        modifier.aspectRatio(4f / 5f).clip(RoundedCornerShape(18.dp)).background(back).padding(28.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        if (style == QuoteStyle.COVER && cover != null) {
            Image(cover, null, Modifier.width(56.dp).height(84.dp).clip(RoundedCornerShape(6.dp)), contentScale = ContentScale.Crop)
        } else Spacer(Modifier.height(4.dp))
        WpText(stringResource(Res.string.notes_quoted, words), size, ink, book = true, lineHeight = 1.4f)
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(quote.title, 14f, ink, weight = FontWeight.SemiBold, maxLines = 2)
                val by = listOfNotNull(quote.author, quote.chapter?.let { stringResource(Res.string.notes_chapter, it) }).joinToString(" · ")
                if (by.isNotEmpty()) WpText(by, 12f, quiet, maxLines = 1)
            }
            WpText("WordPerch", 11f, quiet, weight = FontWeight.SemiBold) // i18n-ignore: the app's name
        }
    }
}

/**
 * Share a quote: pick the card's look, then share it as an image or as text. The caller has already checked the
 * reader has read up to the passage (F-18), so a shared quote never spoils the book.
 */
@Composable
fun ShareQuoteSheet(model: AppModel, bookId: String, quote: SharedQuote, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    val cover = rememberCover(model, bookId)
    var style by remember { mutableStateOf(QuoteStyle.entries.firstOrNull { it.name == model.platform.store.get("quote.style") } ?: QuoteStyle.COVER) }
    val layer = rememberGraphicsLayer()
    fun done(result: Shared, copied: StringResource) = when (result) {
        Shared.SHARED -> onClose()
        Shared.COPIED -> { model.notice = tr(copied); onClose() }
        Shared.NONE -> model.notice = tr(Res.string.notes_share_unavailable)
    }
    WpSheet(stringResource(Res.string.notes_share_title)) {
        Box(Modifier.fillMaxWidth().padding(horizontal = if (wp.isPhone) 8.dp else 40.dp), contentAlignment = Alignment.Center) {
            // A phone-sized card on every screen: 4:5 at full width would run past a tablet's or browser's window.
            val described = stringResource(Res.string.notes_share_card, quote.text)
            QuoteCard(quote, style, cover, Modifier.widthIn(max = 320.dp).fillMaxWidth()
                .semantics { contentDescription = described }
                .drawWithContent { layer.record { this@drawWithContent.drawContent() }; drawLayer(layer) })
        }
        WpSegmented(QuoteStyle.entries.map { it.label }, style.ordinal, {
            style = QuoteStyle.entries[it]; model.platform.store.put("quote.style", style.name)
        })
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            if (model.platform.canShareImages) WpButton(stringResource(Res.string.notes_share_image), {
                scope.launch {
                    val png = runCatching { model.platform.encodePng(layer.toImageBitmap()) }.getOrNull()
                    if (png == null) model.notice = tr(Res.string.notes_share_picture_failed)
                    else done(model.platform.shareImage(png, quote.text), Res.string.notes_share_picture_copied)
                }
            }, icon = WpIcons.share, compact = true)
            WpButton(stringResource(Res.string.notes_share_text), { done(model.platform.share(quote.text), Res.string.notes_share_quote_copied) },
                kind = ButtonKind.SECONDARY, compact = true)
            Spacer(Modifier.weight(1f))
            WpButton(stringResource(Res.string.common_cancel), onClose, kind = ButtonKind.DIMMED, compact = true)
        }
    }
}
