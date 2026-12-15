package wordperch.ui.catalog

import wordperch.study.providers.*
import androidx.compose.ui.test.swipe
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.click
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.printToString
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.toSize
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import java.io.File
import javax.imageio.ImageIO
import kotlinx.coroutines.CoroutineScope
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.put
import org.jetbrains.skia.EncodedImageFormat
import wordperch.client.MemoryStore
import wordperch.client.StoredCookies
import wordperch.client.WordPerchClient
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.CoverSize
import wordperch.ui.kit.NavTab
import wordperch.ui.kit.SettingTrailing
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpAvatar
import wordperch.ui.kit.WpBanner
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCard
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpListRow
import wordperch.ui.kit.WpNavPill
import wordperch.ui.kit.WpPopover
import wordperch.ui.kit.WpProgress
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpSettingsRow
import wordperch.ui.kit.WpSkeleton
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpSwitch
import wordperch.ui.kit.WpTabBar
import wordperch.ui.kit.WpText
import wordperch.ui.kit.WpTheme
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Platform
import wordperch.ui.screens.Route
import wordperch.ui.tokens.Device
import wordperch.ui.tokens.Mode

/** A board size from the prototype, in points; screens render at 1× to compare with its PNG exports. */
private class Size(val width: Int, val height: Int)

private val sizes = mapOf(
    Device.PHONE to Size(402, 874),
    Device.TABLET to Size(1194, 834),
    Device.TV to Size(1920, 1080),
)

/** Every frame the live review renders (WP_LIVE): the parity sizes plus phone landscape and the web. */
private val liveFrames = listOf(
    "phone" to (Device.PHONE to Size(402, 874)),
    "phone-landscape" to (Device.PHONE to Size(874, 402)),
    "tablet" to (Device.TABLET to Size(1194, 834)),
    "tv" to (Device.TV to Size(1920, 1080)),
    "web" to (Device.WEB to Size(1440, 900)),
)

/** The prototype's status bar and home indicator: iPhone 17 Pro and iPad Pro 11-inch. */
private fun safeArea(size: Size) = when (size.width) {
    402 -> androidx.compose.foundation.layout.WindowInsets(top = 54.dp, bottom = 34.dp)
    874 -> androidx.compose.foundation.layout.WindowInsets(left = 54.dp, right = 54.dp, bottom = 21.dp)
    834, 1194 -> androidx.compose.foundation.layout.WindowInsets(top = 32.dp, bottom = 20.dp)
    else -> androidx.compose.foundation.layout.WindowInsets(0, 0, 0, 0)
}

/** One built screen: the parity key it is compared under, and how to reach it from launch. */
private class Shot(
    val key: String,
    val signedIn: Boolean = true,
    val state: ServerState = ServerState.ANSWERS,
    /** A tap at this point of the screen, as a fraction of its size, once the screen has loaded. */
    val tap: Pair<Float, Float>? = null,
    /** After the tap, controls clicked in turn by their label or text (opening a menu, then a row in it). */
    val clicks: List<String> = emptyList(),
    /** Text typed into the screen's first text field once it has loaded, per device ("tv", "phone", "tablet"). */
    val type: Map<String, String> = emptyMap(),
    /** After the clicks, a row scrolled into view by its text. */
    val scrollTo: String? = null,
    val steps: (AppModel) -> Unit = {},
)

private val highlightPreview = listOf("Explain", "My computer")
private val highlightSend = highlightPreview + "Send for approval"
private val noteModels = listOf("Explain", "ChatGPT")
private val notePlan = noteModels + "Sample B"
private val noteSend = notePlan + "Send for approval"

private val largeTextPreviews = setOf("account-leave-large", "account-switch-large", "study-home-large", "recap-people-large", "focus-large", "listen-large",
    "explain-unchecked-large", "quiz-unchecked-large", "quiz-feedback-large", "recap-large", "explain-large")

/**
 * The controls the remote (from the first focus, in every direction) and the keyboard (by Tab) must reach in
 * each study result and its plain fallback (#64). Every control reached must also name itself and be in view.
 */
private val studyTraversal = run {
    val recap = listOf("Quick", "Story", "Deep", "Listen to recap", "Read passage in chapter ", "Timeline", "People", "Together",
        "Highlights", "Quiz me", "Explore this question")
    val explain = listOf("Meaning", "Simplify", "Earlier", "Motives", "Reasoning", "Imagery", "Terms", "Listen to explanation",
        "Read passage in chapter 7", "People", "Together", "Highlights", "Test myself", "Explore this question")
    val passages = listOf("Use passages", "Done", "Read passage in chapter 7")
    mapOf("recap" to recap, "recap-large" to recap, "explain" to explain, "explain-large" to explain,
        "recap-unchecked" to passages, "explain-unchecked" to passages, "explain-unchecked-large" to passages,
        "quiz-unchecked" to listOf("Quiz from passages", "Done", "Read passage in chapter 7"),
        "quiz-unchecked-large" to listOf("Quiz from passages", "Done", "Read passage in chapter 7"),
        "study-malformed" to listOf("Use passages"))
}

private val shots = listOf(
    Shot("home"),
    // #211: the activity indicator beside the Inbox, and Activity open over Home.
    Shot("ai-indicator") { it.withAiActivity() },
    Shot("ai-activity") { it.withAiActivity(open = true) },
    Shot("chats") { it.withChats(); it.tab("chats") },
    Shot("reader-explain") {
        it.withChats(); it.open(Route.Reader("75", "The River Gate"))
        it.askPane = wordperch.ui.screens.AppModel.AskPane("75", "The River Gate", "Explain this passage", "explain",
            "She ran her finger down the tide lines, counting the hours the way her mother had taught her.", 7)
    },
    Shot("reader-select") { it.withChats(); it.tourPanel = "select"; it.open(Route.Reader("75", "The River Gate")) },
    Shot("chat-answer") { it.withChats(); it.open(wordperch.ui.screens.Route.Chat("t-key")) },
    Shot("chat-expanded") { it.withChats(); it.open(Route.Reader("75", "The River Gate")); it.open(Route.Chat("t-key", expanded = true)) },
    // Connect another account (#211): the "ai-" key gives the fake server its Claude, ChatGPT and OpenRouter accounts.
    Shot("ai-chat-connect", clicks = listOf("Claude · Opus 5.5", "Connect another account")) { it.withChats(); it.open(Route.Chat("t-key")) },
    Shot("chat-free-notice", clicks = listOf("Claude · Opus 5.5", "Muse Ember 1.1")) { it.withChats(); it.open(Route.Chat("t-key")) },
    Shot("chat-streaming") { it.withChats(streaming = true); it.open(wordperch.ui.screens.Route.Chat("t-key")) },
    Shot("chat-models", clicks = listOf("Claude · Opus 5.5")) { it.withChats(); it.open(wordperch.ui.screens.Route.Chat("t-key")) },
    // The model menu's OpenRouter list opened out (#241): every free model, and the paid ones waiting on Free models only.
    Shot("chat-models-all", clicks = listOf("Claude · Opus 5.5", "Show all 7"), scrollTo = "Wren 3") {
        it.withChats(); it.open(wordperch.ui.screens.Route.Chat("t-key")) },
    Shot("library") { it.tab("library") },
    Shot("library-chats") { it.withChats(); it.tab("library") },
    Shot("search-chats") { it.withChats(); it.tab("search") },
    // A 20,000-book library scrolled far down (#77): pages load ahead as the reader nears the end, no book twice.
    Shot("library-long") { it.tab("library") },
    Shot("search", type = mapOf("phone" to "dun", "tablet" to "dun", "tv" to "andy")) { it.tab("search") },
    Shot("notebook") { it.tab("notebook") },
    Shot("note-review", clicks = listOf("Review notes")) { it.tab("notebook") },
    Shot("note-anchored") { it.tab("notebook") },
    Shot("note-anchored-detail", clicks = listOf("Duncan feels like the one adult Paul trusts without testing.")) { it.tab("notebook") },
    Shot("cards-home"),
    Shot("saved-study", clicks = listOf("Saved explanation")),
    Shot("note-edit", clicks = listOf("Saved explanation", "Edit note")),
    Shot("cited-words", clicks = listOf("Saved explanation", "Read passage")),
    Shot("cited-changed", clicks = listOf("Saved explanation", "Read passage")),
    // The TV Inbox panel while loading, after loading failed, and with no news (TV only).
    Shot("inbox-loading") { it.tvInbox = true },
    Shot("inbox-failed") { it.tvInbox = true },
    Shot("inbox-empty") { it.tvInbox = true },
    Shot("study-home"),
    Shot("study-home-large"),
    Shot("saved-passage", clicks = listOf("Saved explanation", "Question")),
    Shot("cards-due") { it.tab("notebook") },
    Shot("cards-prompt", clicks = listOf("1 card due")),
    Shot("cards-answer", clicks = listOf("Review due flashcards", "Reveal answer")) { it.tab("notebook") },
    Shot("cards-done", clicks = listOf("Review due flashcards", "Reveal answer", "Got it  ·  3 days")) { it.tab("notebook") },
    Shot("note-options", clicks = listOf("Note options")) { it.tab("notebook") },
    Shot("highlights", clicks = listOf("Highlights")) { it.tab("notebook") },
    Shot("highlights-book", clicks = listOf("Highlights", "All books")) { it.tab("notebook") },
    Shot("highlights-export", clicks = listOf("Highlights", "Export highlights")) { it.tab("notebook") },
    Shot("personalize") { it.tour = "settings:Personalize" },
    Shot("settings-about", scrollTo = "Connected to") { it.tour = "settings:About" },
    Shot("book") { it.open(Route.Book("75", "Dune")) },
    Shot("book-confirm", clicks = listOf("Start over")) { it.tour = "book:75:menu" },
    Shot("book-report", clicks = listOf("Report a problem with this book")) { it.tour = "book:75:menu" },
    Shot("ask-return", clicks = listOf("Ask")) { it.tour = "reader:75:controls" },
    Shot("note-conflict") { it.tour = "reader:75:controls" },
    // A layer already open beneath the comparison, as a note's unsaved changes are (#185).
    Shot("note-conflict-under") { it.tour = "reader:75:controls"; it.layers.open { it.notice = "under"; true } },
    Shot("book-more") { it.tour = "book:75" },
    // A swipe from the leading edge goes back (#102): from a book, never in the reader, a section page first.
    Shot("swipe-book") { it.tour = "book:75" },
    Shot("swipe-reader") { it.tour = "reader:75" },
    Shot("swipe-settings") { it.tour = "settings:Personalize" },
    Shot("note-save") { it.tour = "reader:75:note" },
    Shot("settings-pick", clicks = listOf("Open on")) { it.tour = "settings:Personalize" },
    Shot("note-later", clicks = listOf("Decide later")) { it.tour = "reader:75:controls" },
    Shot("note-proposal-select") { it.tab("notebook") },
    Shot("note-proposal-ready") { it.tab("notebook") },
    Shot("note-proposal") { it.tab("notebook") },
    Shot("note-proposal-text") { it.tab("notebook") },
    Shot("note-proposal-reject") { it.tab("notebook") },
    Shot("note-proposal-rejected") { it.tab("notebook") },
    Shot("note-proposal-applied") { it.tab("notebook") },
    Shot("note-proposal-undone") { it.tab("notebook") },
    Shot("note-proposal-keys") { it.tab("notebook") },
    Shot("note-proposal-conflict") { it.tab("notebook") },
    Shot("note-proposal-resolved") { it.tab("notebook") },
    Shot("note-proposal-offline") { it.tab("notebook") },
    Shot("passage-note", type = mapOf("phone" to "Read this again", "tablet" to "Read this again", "web" to "Read this again")) { it.tour = "reader:75:note" },
    Shot("xray-entry") { it.openXrayOn = "Mara"; it.tour = "reader:75:xray" },
    Shot("xray-description", clicks = listOf("Describe")) { it.openXrayOn = "Mara"; it.tour = "reader:75:xray" },
    // #31: the waits and refusals a screen reader must hear, and the Stop that is always there.
    Shot("xray-preparing", clicks = listOf("Describe")) { it.openXrayOn = "Mara"; it.tour = "reader:75:xray" },
    Shot("ask-waiting") { it.tour = "ask:75:Who has the key?" },
    Shot("ask-stopped", clicks = listOf("Stop")) { it.tour = "ask:75:Who has the key?" },
    Shot("ask-busy") { it.tour = "ask:75:Who has the key?" },
    Shot("word-define") { it.tour = "reader:75:word" },
    Shot("word-translate", clicks = listOf("Translate", "Spanish")) { it.tour = "reader:75:word" },
    Shot("reader") { it.tour = "reader:75:page" },
    Shot("reader-controls", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    // A tap on the bar's line shows the chapter's and the book's progress, which the bar no longer spells out (#73).
    Shot("reader-progress", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    // PDFs in their original layout (#124): a text PDF shown as Original, its Display choice, a zoomed TV page,
    // a scan (pages only), and the choice offered while a text PDF reads as text.
    Shot("reader-pdf-original") { it.platform.store.put("reader.pdfView.75", "original"); it.open(Route.Reader("75", "The Tide Clock")) },
    Shot("reader-pdf-display", clicks = listOf("Display")) { it.platform.store.put("reader.pdfView.75", "original"); it.open(Route.Reader("75", "The Tide Clock")) },
    Shot("reader-pdf-zoom", tap = 0.5f to 0.5f) { it.platform.store.put("reader.pdfView.75", "original"); it.open(Route.Reader("75", "The Tide Clock")) },
    Shot("reader-pdf-scan") { it.open(Route.Reader("75", "Harbor Survey")) },
    // Marks on original pages (#124): words chosen with a long press and a drag, the Bookmarks list, and a long press
    // on a scan, which has no words to highlight.
    Shot("reader-pdf-choose") { it.platform.store.put("reader.pdfView.75", "original"); it.open(Route.Reader("75", "The Tide Clock")) },
    Shot("reader-pdf-bookmarks", clicks = listOf("Bookmarks")) { it.platform.store.put("reader.pdfView.75", "original"); it.open(Route.Reader("75", "The Tide Clock")) },
    Shot("reader-pdf-scan-press") { it.open(Route.Reader("75", "Harbor Survey")) },
    // Comics and manga (#125): a pair of pages, a spread alone, a manga right to left, Display, zoom and the end of an issue.
    Shot("reader-comic") { it.open(Route.Reader("75", "Sky Harbor #1")) },
    Shot("reader-comic-spread") { it.open(Route.Reader("75", "Sky Harbor #1")) },
    Shot("reader-manga") { it.open(Route.Reader("75", "Lantern Alley #1")) },
    Shot("reader-comic-display", clicks = listOf("Display")) { it.open(Route.Reader("75", "Sky Harbor #1")) },
    Shot("reader-comic-zoom", tap = 0.5f to 0.5f) { it.open(Route.Reader("75", "Sky Harbor #1")) },
    Shot("reader-comic-end") { it.open(Route.Reader("75", "Sky Harbor #1")) },
    Shot("reader-manga-end") { it.open(Route.Reader("75", "Lantern Alley #1")) },
    // The next issue the library has is #4 (#136): the end of the issue says #2 and #3 aren't there.
    Shot("reader-comic-end-gap") { it.open(Route.Reader("75", "Sky Harbor #1")) },
    Shot("book-details", clicks = listOf("Details")) { it.open(Route.Book("75", "Dune")) },
    Shot("connector", clicks = listOf("Try the connector", "Link a computer")) { it.tour = "settings:Intelligence" },
    Shot("plan-ready", clicks = listOf("Personal connections")) { it.tour = "settings:Intelligence" },
    Shot("plan-choices", clicks = listOf("Personal connections", "Model")) { it.tour = "settings:Intelligence" },
    Shot("plan-pending", clicks = listOf("Personal connections", "Model", "Sample B", "Request explanation")) { it.tour = "settings:Intelligence" },
    Shot("plan-answer", clicks = listOf("Personal connections", "Model", "Sample B", "Request explanation")) { it.tour = "settings:Intelligence" },
    Shot("model-next-ask", clicks = listOf("Sample A", "Sample B")) { it.tour = "ask:75:Who has the key?" },
    Shot("model-advice", clicks = listOf("By feature", "Explain")) { it.tour = "settings:Intelligence" },
    Shot("model-quality", clicks = listOf("By feature", "Explain", "Quality")) { it.tour = "settings:Intelligence" },
    Shot("model-pin", clicks = listOf("By feature", "Explain", "Quality", "Use Sample B")) { it.tour = "settings:Intelligence" },
    Shot("model-missing") { it.tour = "settings:Intelligence" },
    Shot("model-override", clicks = listOf("By feature", "Explain", "Gemma 3")) { it.tour = "settings:Intelligence" },
    Shot("activity", clicks = listOf("Recent activity")) { it.tour = "settings:Intelligence" },
    // Usage, limits and uncertain charges (#52), all with stand-in providers and costs: a reader at 80 % of a daily
    // limit and at it, provider receipts with an unconfirmed one, an answer's receipt, and the owner's limits.
    Shot("usage-warning") { it.tour = "settings:Intelligence" },
    Shot("usage-stopped") { it.tour = "settings:Intelligence" },
    Shot("usage-activity", clicks = listOf("Recent activity", "Mark as not charged")) { it.tour = "settings:Intelligence" },
    Shot("usage-about", clicks = listOf("Explain", "About this answer")) { it.tab("notebook") },
    Shot("usage-admin", clicks = listOf("Permissions")) { it.reset(wordperch.ui.screens.Route.Admin("readers")) },
    Shot("account-leave", clicks = listOf("Sign out")) { it.tour = "settings:Account" },
    Shot("account-leave-large", clicks = listOf("Sign out")) { it.tour = "settings:Account" },
    Shot("account-leave-detail", clicks = listOf("Sign out", "ChatGPT · Account 2")) { it.tour = "settings:Account" },
    Shot("account-leave-back", clicks = listOf("Sign out", "ChatGPT · Account 2", "Sign out and revoke", "Back to accounts")) { it.tour = "settings:Account" },
    Shot("account-leave-key", clicks = listOf("Sign out", "OpenRouter")) { it.tour = "settings:Account" },
    Shot("account-leave-cancel", clicks = listOf("Sign out", "Cancel")) { it.tour = "settings:Account" },
    Shot("account-leave-delete", clicks = listOf("Delete my profile", "Review deletion")) { it.tour = "settings:Account" },
    Shot("account-leave-server", clicks = listOf("Change", "Continue")) { it.tour = "settings:Library and server" },
    Shot("reading-apps", clicks = listOf("Reading apps")) { it.tour = "settings:Library and server" },
    // Books kept for reading without the server (#93): Details' Keep on this device off and on, the offline mark on
    // covers, Settings' downloads, Home while the library is down, and the owner's cap in server admin.
    Shot("offline-details", clicks = listOf("Details")) { it.open(Route.Book("75", "Dune")) },
    Shot("offline-kept", clicks = listOf("Details")) { it.open(Route.Book("75", "Dune")) },
    Shot("offline-covers") { it.tab("library") },
    Shot("offline-library-down"),
    // A comic kept on this device opens while the server can't give it: pages, place and next issue from the device (#125).
    Shot("offline-comic") { it.open(Route.Reader("75", "Sky Harbor #1")) },
    Shot("offline-settings") { it.tour = "settings:Library and server" },
    Shot("admin-offline-copies") { it.reset(wordperch.ui.screens.Route.Admin("settings")) },
    // Lending a book to another reader in the household (#100): a borrowed book, the lender's Lend page, the
    // borrower's Renew and Give back, and the owner's switch.
    Shot("book-borrowed") { it.open(Route.Book("75", "Dune")) },
    Shot("book-borrowed-menu", clicks = listOf("Borrowed from Sam")) { it.tour = "book:75:menu" },
    Shot("book-lend", clicks = listOf("Lend")) { it.tour = "book:75:menu" },
    Shot("admin-lending") { it.reset(wordperch.ui.screens.Route.Admin("settings")) },
    Shot("reading-apps-made", clicks = listOf("Reading apps", "Make password")) { it.tour = "settings:Library and server" },
    Shot("ai-agents", clicks = listOf("AI agents")) { it.tour = "settings:Library and server" },
    Shot("ai-agents-made", clicks = listOf("AI agents", "Make token")) { it.tour = "settings:Library and server" },
    Shot("automations", clicks = listOf("Automations")) { it.tour = "settings:Library and server" },
    Shot("automations-setup", clicks = listOf("Automations", "Set up")) { it.tour = "settings:Library and server" },
    Shot("plugins-registry", clicks = listOf("Browse")) { it.reset(wordperch.ui.screens.Route.Admin("plugins")) },
    Shot("plugins-reader", clicks = listOf("Plugins")) { it.tour = "settings:Library and server" },
    // What a plugin adds as data (#107): its Settings page, before and after a change, its card on a book's Details,
    // and its row in the reader's More menu, opened as a sheet.
    Shot("plugin-ui-settings", clicks = listOf("Study style")) { it.tour = "settings:Library and server" },
    Shot("plugin-ui-settings-changed", clicks = listOf("Study style", "Chapter summaries", "Searching")) { it.tour = "settings:Library and server" },
    Shot("plugin-ui-book", clicks = listOf("Details")) { it.open(Route.Book("75", "Dune")) },
    Shot("plugin-ui-book-tv", clicks = listOf("Study this book")) { it.open(Route.Book("75", "Dune")) },
    Shot("plugin-ui-reader", tap = 0.5f to 0.45f, clicks = listOf("More", "Review later")) { it.tour = "reader:75:page" },
    Shot("account-empty", clicks = listOf("Delete my profile")) { it.tour = "settings:Account" },
    Shot("account-chatgpt", clicks = listOf("ChatGPT")) { it.tour = "settings:Intelligence" },
    Shot("account-expired", clicks = listOf("ChatGPT")) { it.tour = "settings:Intelligence" },
    Shot("account-switch", clicks = listOf("ChatGPT", "Account 2 · Switch or add", "Account 1")) { it.tour = "settings:Intelligence" },
    Shot("account-switch-large", clicks = listOf("ChatGPT", "Account 2 · Switch or add")) { it.tour = "settings:Intelligence" },
    Shot("account-uncertain", clicks = listOf("ChatGPT", "Sign out and revoke")) { it.tour = "settings:Intelligence" },
    Shot("account-closing", clicks = listOf("ChatGPT")) { it.tour = "settings:Intelligence" },
    Shot("account-review") { it.tour = "settings:Intelligence" },
    Shot("account-key-review", clicks = listOf("OpenRouter")) { it.tour = "settings:Intelligence" },
    Shot("account-models", clicks = listOf("ChatGPT", "Preferred model")) { it.tour = "settings:Intelligence" },
    Shot("account-model-saved", clicks = listOf("ChatGPT", "Preferred model", "Birch")) { it.tour = "settings:Intelligence" },
    Shot("account-model-missing", clicks = listOf("ChatGPT", "Preferred model")) { it.tour = "settings:Intelligence" },
    Shot("account-model-limit", clicks = listOf("ChatGPT", "Preferred model")) { it.tour = "settings:Intelligence" },
    Shot("account-dismiss", clicks = listOf("ChatGPT", "Dismiss warning")) { it.tour = "settings:Intelligence" },
    Shot("account-limits", clicks = listOf("ChatGPT", "Model capabilities")) { it.tour = "settings:Intelligence" },
    Shot("account-signed-in", clicks = listOf("ChatGPT", "Continue with ChatGPT")) { it.tour = "settings:Intelligence" },
    Shot("account-revoked", clicks = listOf("ChatGPT", "Continue with ChatGPT", "Got it", "Sign out and revoke")) { it.tour = "settings:Intelligence" },
    Shot("account-identity", clicks = listOf("ChatGPT", "Continue with ChatGPT")) { it.tour = "settings:Intelligence" },
    Shot("account-router", clicks = listOf("OpenRouter")) { it.tour = "settings:Intelligence" },
    Shot("account-removed", clicks = listOf("OpenRouter", "Connect OpenRouter", "Remove from this device")) { it.tour = "settings:Intelligence" },
    Shot("companion-start") { it.tour = "settings:Intelligence" },
    Shot("companion-wait", clicks = listOf("Request sample")) { it.tour = "settings:Intelligence" },
    Shot("companion-stop", clicks = listOf("Request sample", "Cancel request")) { it.tour = "settings:Intelligence" },
    Shot("companion-result", clicks = listOf("Request sample")) { it.tour = "settings:Intelligence" },
    Shot("intelligence") { it.tour = "settings:Intelligence" },
    Shot("settings") { it.tab("settings") },
    // Home's curated rows (#99), and one of them turned off in Settings.
    Shot("home-curated"),
    Shot("home-borrowed"),
    Shot("home-curated-off") { it.arrangeHome(it.homeRows.map { r -> if (r.id == "season") r.copy(shown = false) else r }) },
    Shot("home-curated-settings") { it.tour = "settings:Reading" },
    // The owner's Home controls (#99): previews, a theme turned off, one pinned, the layout frozen, and a date added.
    Shot("admin-home") { it.reset(wordperch.ui.screens.Route.Admin("home")) },
    // Reading speed, behind every time estimate (#181).
    Shot("settings-reading") { it.tour = "settings:Reading" },
    Shot("sign-in", signedIn = false),
    // A household's first-run setup (#76), in a browser: each step, its errors, Admin's card, and a whole walk counted in taps.
    Shot("setup-welcome", signedIn = false) { it.reset(wordperch.ui.screens.Route.Setup) },
    Shot("setup-library", signedIn = false) { it.reset(wordperch.ui.screens.Route.Setup) },
    Shot("setup-preview", signedIn = false) { it.reset(wordperch.ui.screens.Route.Setup) },
    Shot("setup-preview-empty", signedIn = false) { it.reset(wordperch.ui.screens.Route.Setup) },
    Shot("setup-invite", signedIn = false) { it.reset(wordperch.ui.screens.Route.Setup) },
    Shot("setup-read", signedIn = false) { it.reset(wordperch.ui.screens.Route.Setup) },
    Shot("setup-ready", signedIn = false) { it.reset(wordperch.ui.screens.Route.Setup) },
    Shot("setup-walk", signedIn = false) { it.reset(wordperch.ui.screens.Route.Setup) },
    Shot("admin-setup", signedIn = false) { it.reset(wordperch.ui.screens.Route.Admin("")) },
    // A phone or TV reaching a server that isn't set up yet.
    Shot("finish-on-web", signedIn = false) { it.reset(wordperch.ui.screens.Route.FinishOnWeb("https://books.example.com")) },
    // After setup (#196): a reader whose account sees no library, invitations that expired or are someone else's,
    // and a TV dropping its code for a new one.
    Shot("home-no-library"),
    Shot("sign-in-invite-expired", signedIn = false),
    Shot("sign-in-invite-other", signedIn = false),
    Shot("pair-new-code", signedIn = false) { it.reset(wordperch.ui.screens.Route.Pair) },
    // Sign-in with the owner's identity provider beside Kavita, its result, linking it in Settings, and reader permissions.
    Shot("oidc-sign-in", signedIn = false),
    Shot("oidc-sign-in-not-linked", signedIn = false) { it.signInResult = "oidc_not_linked" },
    Shot("oidc-account-link") { it.tour = "settings:Account" },
    Shot("oidc-admin-permissions", clicks = listOf("Permissions")) { it.reset(wordperch.ui.screens.Route.Admin("readers")) },
    Shot("oidc-admin-invite", clicks = listOf("Invite a reader")) { it.reset(wordperch.ui.screens.Route.Admin("readers")) },
    // #138: the owner's provider, password switch and group permissions; sign-in with the provider only; a scanned TV code.
    Shot("oidc-admin-sign-in") { it.reset(wordperch.ui.screens.Route.Admin("sign-in")) },
    Shot("oidc-sign-in-provider-only", signedIn = false),
    Shot("oidc-pair-scanned") { it.pairFromLink("Q5P7SQT3", kotlin.time.Clock.System.now().epochSeconds) },
    // The owner's AI page with the container engine and agent programs (#178): rootless, rootful, and none.
    // AI accounts (#101): the list on every device; Connect's sheet in each state on phone, tablet and web; the TV's QR code.
    Shot("ai-accounts") { it.tour = "settings:Intelligence" },
    Shot("ai-code", clicks = listOf("Connect")) { it.tour = "settings:Intelligence" },
    Shot("ai-qr", clicks = listOf("Connect", "Scan to sign in on another device")) { it.tour = "settings:Intelligence" },
    Shot("ai-done", clicks = listOf("Connect")) { it.tour = "settings:Intelligence" },
    Shot("ai-expired", clicks = listOf("Connect")) { it.tour = "settings:Intelligence" },
    Shot("ai-refused", clicks = listOf("Connect")) { it.tour = "settings:Intelligence" },
    Shot("ai-cancelled", clicks = listOf("Connect")) { it.tour = "settings:Intelligence" },
    Shot("ai-key", clicks = listOf("Replace key", "Replace key")) { it.tour = "settings:Intelligence" },
    Shot("ai-disconnect", clicks = listOf("Disconnect")) { it.tour = "settings:Intelligence" },
    Shot("ai-tv-qr", clicks = listOf("Show QR")) { it.tour = "settings:Intelligence" },
    // Each reader's own Claude plan (#155): its page signed out and signed in, the pasted code, Scan to sign in, and
    // the phone's check after scanning another screen's QR code. The TV shows the page and its QR code only.
    Shot("ai-claude", clicks = listOf("Claude")) { it.tour = "settings:Intelligence" },
    Shot("ai-claude-plan", clicks = listOf("Claude")) { it.tour = "settings:Intelligence" },
    Shot("ai-claude-paste", clicks = listOf("Claude", "Sign in")) { it.tour = "settings:Intelligence" },
    Shot("ai-claude-scan", clicks = listOf("Claude", "Scan to sign in")) { it.tour = "settings:Intelligence" },
    Shot("ai-claude-confirm") { it.tour = "settings:Intelligence"; it.pendingAiHandoff = "claude" to "qr-" + "7".repeat(40) },
    // The operator's ChatGPT plan through Codex (#170): OpenAI's page and code with a QR for another device, the
    // account setting that is off, connected, and the row another reader sees.
    Shot("ai-codex-code", clicks = listOf("Connect")) { it.tour = "settings:Intelligence" },
    Shot("ai-codex-qr", clicks = listOf("Connect", "Scan to sign in on another device")) { it.tour = "settings:Intelligence" },
    Shot("ai-codex-setting", clicks = listOf("Connect")) { it.tour = "settings:Intelligence" },
    Shot("ai-codex-done") { it.tour = "settings:Intelligence" },
    Shot("ai-codex-other") { it.tour = "settings:Intelligence" },
    // #27: what one account may run, who pays and what it receives; and a kept key the server no longer offers.
    Shot("ai-permissions", clicks = listOf("May run Explain, Recaps and Quizzes · Needs sign-in again")) { it.tour = "settings:Intelligence" },
    Shot("ai-leftover", clicks = listOf("OpenAI API key")) { it.tour = "settings:Intelligence" },
    // The one-time consent before a key sends text off the server (#17), under the account's permissions: with spend
    // bounds for OpenRouter, and without for OpenAI.
    Shot("ai-consent", clicks = listOf("May run Explain, Recaps and Quizzes · Needs sign-in again", "Sending your text")) { it.tour = "settings:Intelligence" },
    Shot("ai-consent-openai", clicks = listOf("May run Explain", "Sending your text")) { it.tour = "settings:Intelligence" },
    // #207: a household whose owner allowed OpenCode, with OpenRouter its first service, and no model of its own.
    // OpenCode's page (on a TV, a QR code for the phone), the OpenRouter key's page before a key, its sheet, the page
    // once a key is checked and allowed, and the owner's switch.
    Shot("ai-opencode", clicks = listOf("OpenCode")) { it.tour = "settings:Intelligence" },
    Shot("ai-router-add", clicks = listOf("OpenCode", "Add your key")) { it.tour = "settings:Intelligence" },
    Shot("ai-router-key", clicks = listOf("OpenCode", "Add your key", "Add your key")) { it.tour = "settings:Intelligence" },
    Shot("ai-router-on", clicks = listOf("OpenCode", "Connected")) { it.tour = "settings:Intelligence" },
    // Free models' terms, before they're accepted: the sheet opens by itself on the key's page; a TV hands it to the phone.
    Shot("ai-router-terms", clicks = listOf("OpenCode", "Connected")) { it.tour = "settings:Intelligence" },
    Shot("ai-router-terms-tv", clicks = listOf("OpenCode", "Accept on phone")) { it.tour = "settings:Intelligence" },
    Shot("admin-opencode") { it.reset(wordperch.ui.screens.Route.Admin("ai")) },
    Shot("admin-libraries") { it.reset(wordperch.ui.screens.Route.Admin("libraries")) },
    Shot("admin-libraries-add", clicks = listOf("Add library")) { it.reset(wordperch.ui.screens.Route.Admin("libraries")) },
    Shot("admin-libraries-remove", clicks = listOf("Remove")) { it.reset(wordperch.ui.screens.Route.Admin("libraries")) },
    Shot("admin-libraries-none", clicks = listOf("Add library")) { it.reset(wordperch.ui.screens.Route.Admin("libraries")) },
    // #186: a library whose readers link their own accounts, as the owner adds one and as a reader links theirs.
    Shot("admin-libraries-accounts", clicks = listOf("Add library", "Library server")) { it.reset(wordperch.ui.screens.Route.Admin("libraries")) },
    Shot("your-libraries", scrollTo = "Your libraries") { it.tour = "settings:Library and server" },
    Shot("your-libraries-link", scrollTo = "Your libraries", clicks = listOf("Link")) { it.tour = "settings:Library and server" },
    Shot("your-libraries-linked", clicks = listOf("Town library")) { it.tour = "settings:Library and server" },
    Shot("admin-containers-ready") { it.reset(wordperch.ui.screens.Route.Admin("ai")) },
    Shot("admin-containers-claude", scrollTo = "Prepare books") { it.reset(wordperch.ui.screens.Route.Admin("ai")) },
    Shot("admin-containers-codex", scrollTo = "No jobs yet. Choose books below to prepare their recaps.") { it.reset(wordperch.ui.screens.Route.Admin("ai")) },
    Shot("admin-containers-rootful") { it.reset(wordperch.ui.screens.Route.Admin("ai")) },
    Shot("admin-containers-unavailable") { it.reset(wordperch.ui.screens.Route.Admin("ai")) },
    // Docker Desktop on a Mac: its own virtual machine, so no rootful warning (#179).
    Shot("admin-containers-vm") { it.reset(wordperch.ui.screens.Route.Admin("ai")) },
    // Long-running server work (#150): the owner's Admin → Jobs, and a reader's read-only list in About (on a TV too).
    Shot("jobs-admin") { it.reset(wordperch.ui.screens.Route.Admin("jobs")) },
    Shot("keys-admin") { it.reset(wordperch.ui.screens.Route.Admin("keys")) },
    Shot("keys-admin-made", clicks = listOf("Make key")) { it.reset(wordperch.ui.screens.Route.Admin("keys")) },
    Shot("api-keys", clicks = listOf("API keys")) { it.tour = "settings:Library and server" },
    Shot("api-keys-made", clicks = listOf("API keys", "Make key")) { it.tour = "settings:Library and server" },
    Shot("api-keys-list", clicks = listOf("API keys"), scrollTo = "Revoked and expired") { it.tour = "settings:Library and server" },
    Shot("jobs-reader", scrollTo = "Back up the server") { it.tour = "settings:About" },
    // The owner turned off Intelligence, downloads and uploads for this reader: compare with home, search, settings,
    // the reader's controls and the book menu, which offer them.
    Shot("limits-home"),
    Shot("limits-search", type = mapOf("phone" to "dun", "tablet" to "dun", "tv" to "andy")) { it.tab("search") },
    Shot("limits-settings") { it.tab("settings") },
    // The reader's accounts on their server (#91): the list (read-only on TV), one account's page, and its sheets.
    Shot("accounts") { it.tour = "settings:Connected accounts" },
    Shot("accounts-detail", clicks = listOf("Kavita account")) { it.tour = "settings:Connected accounts" },
    Shot("accounts-replace", clicks = listOf("Kavita account", "Replace")) { it.tour = "settings:Connected accounts" },
    Shot("accounts-remove", clicks = listOf("Kavita account", "Remove")) { it.tour = "settings:Connected accounts" },
    // Your reading (#140): the statistics and goals (read-only on TV), the year's figures, and one book's dates.
    Shot("reading-stats") { it.tour = "settings:Your reading" },
    Shot("reading-stats-year", clicks = listOf("This year"), scrollTo = "Books") { it.tour = "settings:Your reading" },
    Shot("reading-stats-book", clicks = listOf("The River Gate", "Change")) { it.tour = "settings:Your reading" },
    // A reader's own fonts and the page's fine layout (#144).
    Shot("fonts", clicks = listOf("Your fonts")) { it.tour = "settings:Reading" },
    Shot("fonts-family", clicks = listOf("Your fonts", "Harbor Display")) { it.tour = "settings:Reading" },
    Shot("page-display-fonts") { it.platform.store.put("reader.font", "font:Harbor Display"); it.tour = "reader:75:type" },
    // Collections and smart shelves (#135): the Library's Shelves, a collection, a smart shelf and its rules, a new
    // collection, Home's shelf rows and Add to collection from a book's menu. A TV browses them and changes nothing.
    Shot("shelves", clicks = listOf("Shelves")) { it.tab("library") },
    Shot("shelf-collection") { it.tab("library"); it.open(Route.Shelf("shelf", "shelf-evenings", "Long evenings")) },
    Shot("shelf-shared") { it.tab("library"); it.open(Route.Shelf("shelf", "shelf-family", "Family favorites")) },
    Shot("shelf-smart") { it.tab("library"); it.open(Route.Shelf("shelf", "shelf-unread-sf", "Unread science fiction")) },
    Shot("shelf-smart-edit") { it.tab("library"); it.open(Route.Shelf("shelf-edit", "shelf-unread-sf", "Unread science fiction")) },
    Shot("shelf-new-collection") { it.tab("library"); it.open(Route.Shelf("shelf-new", "collection", "New collection")) },
    Shot("shelf-arrange") { it.tab("library"); it.open(Route.Shelf("shelf-arrange", "shelf-evenings", "Long evenings")) },
    // Owned, read and missing volumes (#136): The Tide Atlas owns 1, 2, 2.5 and 4 of 6.
    Shot("series-gaps") { it.tab("series"); it.open(Route.Shelf("series", "s-tide", "The Tide Atlas")) },
    Shot("series-tab") { it.tab("series") },
    Shot("series-gaps-hidden") { it.tab("series"); it.open(Route.Shelf("series", "s-tide", "The Tide Atlas")) },
    Shot("home-curated-series-gap", scrollTo = "What comes next in series you're reading"),
    Shot("shelves-arrange") { it.tab("library"); it.open(Route.Shelf("shelves-arrange", "", "Arrange shelves")) },
    Shot("home-shelves", scrollTo = "Long evenings"),
    Shot("book-menu-collections", clicks = listOf("Add to collection")) { it.tour = "book:75:menu" },
    Shot("page-display-custom", clicks = listOf("Layout")) {
        it.platform.store.put("reader.paragraphs", "0.6"); it.platform.store.put("reader.indent", "medium"); it.tour = "reader:75:type"
    },
    Shot("page-own-font") {
        for ((k, v) in listOf("reader.font" to "font:Harbor Display", "reader.indent" to "medium", "reader.paragraphs" to "none",
            "reader.justify" to "on", "reader.letters" to "loose")) it.platform.store.put(k, v)
        it.tour = "reader:75:page"
    },
    // With Intelligence off, the page says nothing about AI accounts.
    Shot("limits-accounts") { it.tour = "settings:Connected accounts" },
    Shot("limits-reader") { it.tour = "reader:75:controls" },
    Shot("limits-book-menu") { it.tour = "book:75:menu" },
    Shot("errors", state = ServerState.UNREACHABLE),
    Shot("loading", state = ServerState.SLOW),
    // The reader's modes, for the live review.
    Shot("focus", clicks = listOf("Play")) { it.tour = "reader:75:focus" },
    Shot("focus-paused") { it.tour = "reader:75:focus" },
    Shot("listen") { it.tour = "reader:75:listen" },
    Shot("listen-sleep") { it.tour = "reader:75:sleep" },
    Shot("focus-large") { it.tour = "reader:75:focus" },
    Shot("focus-long") { it.tour = "reader:75:focus" },
    Shot("focus-long-2") { it.tour = "reader:75:focus" },
    Shot("focus-long-split") { it.tour = "reader:75:focus" },
    Shot("listen-large") { it.tour = "reader:75:listen" },
    Shot("page-display") { it.tour = "reader:75:type" },
    Shot("page-contents") { it.tour = "reader:75:contents" },
    Shot("page-menu", tap = 0.5f to 0.45f, clicks = listOf("Display")) { it.tour = "reader:75:page" },
    Shot("page-menu-layout", tap = 0.5f to 0.45f, clicks = listOf("Display", "Layout")) { it.tour = "reader:75:page" },
    Shot("page-more", tap = 0.5f to 0.45f, clicks = listOf("More")) { it.tour = "reader:75:page" },
    Shot("focus-menu", clicks = listOf("Display")) { it.tour = "reader:75:focus" },
    Shot("next-chapter") { it.tour = "reader:75:next" },
    // One chapter at a time (#181): Page stops at each chapter's end with Complete chapter; the bars cover the chapter.
    Shot("page-chapter-end") { it.tour = "reader:75:end" },
    Shot("page-chapter-bars", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("highlight-plan-models", clicks = noteModels) { it.tab("notebook") },
    Shot("highlight-plan-review", clicks = notePlan) { it.tab("notebook") },
    Shot("highlight-plan-pending", clicks = noteSend) { it.tab("notebook") },
    Shot("highlight-plan-answer", clicks = noteSend) { it.tab("notebook") },
    Shot("highlight-plan-limit", clicks = noteSend) { it.tab("notebook") },
    Shot("highlight-confirm", clicks = highlightPreview) { it.tab("notebook") },
    Shot("highlight-pending", clicks = highlightSend) { it.tab("notebook") },
    Shot("highlight-answer", clicks = highlightSend) { it.tab("notebook") },
    Shot("highlight-declined", clicks = highlightSend) { it.tab("notebook") },
    Shot("highlight-saved", clicks = highlightSend + "Save to Notes") { it.tab("notebook") },
    Shot("compare-pick", clicks = listOf("Compare")) { it.tour = "ask:75:Recap" },
    Shot("compare-recap", clicks = listOf("Compare", "Compare with Gemma 3")) { it.tour = "ask:75:Recap" },
    Shot("compare-explain", clicks = listOf("Explain", "Compare", "Compare with Gemma 3")) { it.tab("notebook") },
    Shot("model-picker", clicks = listOf("Qwen 2.5")) { it.tour = "ask:75:Recap" },
    Shot("recap-preparing") { it.tour = "ask:75:Recap" },
    Shot("recap-stopped", clicks = listOf("Stop")) { it.tour = "ask:75:Recap" },
    Shot("recap-blocked") { it.tour = "ask:75:Recap" },
    Shot("quiz-short") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-preparing") { it.tour = "ask:75:Quiz me" },
    Shot("explain-preparing", clicks = listOf("Explain")) { it.tab("notebook") },
    Shot("recap") { it.tour = "ask:75:Recap" },
    // The personal recap (#61): its setup before anything is sent, the latest sitting, one person's side, and a saved one.
    Shot("recap-setup") { it.tour = "ask:75:Recap" },
    Shot("recap-setup-since") { it.tour = "ask:75:Recap" },
    Shot("recap-setup-person") { it.tour = "ask:75:Recap" },
    Shot("recap-setup-home"),
    Shot("recap-people") { it.tour = "ask:75:Recap" },
    Shot("recap-people-large") { it.tour = "ask:75:Recap" },
    Shot("recap-large") { it.tour = "ask:75:Recap" },
    Shot("explain-large", clicks = listOf("Explain")) { it.tab("notebook") },
    Shot("explain-people", clicks = listOf("Explain")) { it.tab("notebook") },
    Shot("recap-paused") { it.tour = "ask:75:Recap" },
    Shot("chapter-recap") { it.tour = "ask:75:Recap chapter 4" },
    Shot("explain-saved", clicks = listOf("Explain", "Save explanation")) { it.tab("notebook") },
    Shot("explain", clicks = listOf("Explain")) { it.tab("notebook") },
    Shot("explain-paused", clicks = listOf("Explain")) { it.tab("notebook") },
    Shot("detail", clicks = listOf("Explain", "Terms")) { it.tab("notebook") },
    Shot("quiz") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-feedback") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-return") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-results-return") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-recap-return") { it.tour = "ask:75:Recap" },
    // A missed question saved as a flashcard on its feedback screen shows as saved again in the results (#22).
    Shot("quiz-card-saved") { it.tour = "ask:75:Quiz me" },
    // Tap-first quizzes (#112): every kind of question answered by tapping, with feedback in place.
    Shot("quiz-right") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-feedback-large") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-truefalse") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-truefalse-answer") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-order") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-order-checked") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-recall") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-recall-typing") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-recall-graded") { it.tour = "ask:75:Quiz me" },
    // Results below the quality bar (#64) and the plain fallback a reader sees instead.
    Shot("explain-unchecked", clicks = listOf("Explain")) { it.tab("notebook") },
    Shot("explain-unchecked-passages", clicks = listOf("Explain", "Use passages")) { it.tab("notebook") },
    Shot("explain-unchecked-large", clicks = listOf("Explain")) { it.tab("notebook") },
    Shot("recap-unchecked") { it.tour = "ask:75:Recap" },
    Shot("quiz-unchecked") { it.tour = "ask:75:Quiz me" },
    Shot("quiz-unchecked-large") { it.tour = "ask:75:Quiz me" },
    Shot("study-malformed") { it.tour = "ask:75:Recap" },
    Shot("chapter-end") { it.tour = "debrief:75:4" },
    // A conversation about the passage on screen (#55), against the simulated transport.
    // Each tab keeps its place; tapping the tab showing returns to its root, then its top (#103).
    Shot("tab-place") { it.tab("library") },
    Shot("tab-top"),
    Shot("talk-ready", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-answering", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-still", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-dropped", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-text", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-denied", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-keys", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-end", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-leave", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
    Shot("talk-listening", tap = 0.5f to 0.45f) { it.tour = "reader:75:page" },
)

/** Scenes that only a touch screen or only a keyboard exercises. */
private fun skipped(device: Device, frame: String, key: String) = when (key) {
    // A TV reaches the progress popover with Down to the line; the reader and focus scenes check it there (#73).
    "reader-progress" -> device == Device.TV
    "talk-text", "talk-denied", "talk-listening" -> device == Device.TV
    // A TV pairs instead of signing in, and only a TV shows a pairing code (#196).
    "sign-in-invite-expired", "sign-in-invite-other" -> device == Device.TV
    "pair-new-code" -> device != Device.TV
    // A TV browses shelves but makes and changes them nowhere: no editor, arranging or Add to collection (#135).
    "shelf-smart-edit", "shelf-new-collection", "shelf-arrange", "shelves-arrange", "book-menu-collections" -> device == Device.TV
    // A TV shows Your reading without changing it, so there are no dates to correct (#140).
    "reading-stats-book" -> device == Device.TV
    // A TV's Display steps through presets with the remote; Custom is on touch screens and the web (#144).
    "page-display-custom" -> device == Device.TV
    // A TV lists and filters highlights but exports nothing (#143).
    "highlights-export" -> device == Device.TV
    "talk-keys" -> frame !in setOf("tablet", "web")
    // Select zooms a PDF page only on a TV; a TV has no Details tab or original file to download (#124).
    "reader-pdf-zoom" -> device != Device.TV
    // Select zooms a comic's screen on a TV; a touch screen pinches, which a render can't show (#125).
    "reader-comic-zoom" -> device != Device.TV
    // A TV shows marks on a PDF's pages but doesn't make them.
    "reader-pdf-choose", "reader-pdf-bookmarks", "reader-pdf-scan-press" -> device == Device.TV
    "book-details" -> device == Device.TV
    // A shared TV doesn't lend or manage loans; it shows a borrowed book's page (#100).
    "book-borrowed-menu", "book-lend" -> device == Device.TV
    // A TV's tabs show only on their root screens, so there is no deeper place to keep there.
    "tab-place" -> device == Device.TV
    // A remote's focus and the TV's spoken note (#185).
    "book-more", "note-save" -> device != Device.TV
    // Reading-app passwords are made from a reader's own sign-in; a TV has no such row.
    "reading-apps", "reading-apps-made" -> device == Device.TV
    // The app's own back swipe runs on an iPhone and iPad; a browser and Android go back their own way.
    "swipe-book", "swipe-reader", "swipe-settings" -> device == Device.TV || device == Device.WEB
    // A TV signs in to nothing: it shows the accounts and a QR code. Phones, tablets and the web never show the TV's.
    "ai-tv-qr" -> device != Device.TV
    "ai-claude-paste", "ai-claude-confirm" -> device == Device.TV
    "ai-codex-code", "ai-codex-qr", "ai-codex-setting" -> device == Device.TV
    "ai-code", "ai-qr", "ai-done", "ai-expired", "ai-refused", "ai-cancelled", "ai-key", "ai-disconnect",
    "ai-permissions", "ai-leftover", "ai-consent", "ai-consent-openai" -> device == Device.TV
    "ai-router-add", "ai-router-key", "ai-router-on", "ai-router-terms", "admin-opencode" -> device == Device.TV
    "ai-router-terms-tv" -> device != Device.TV
    // Agent tokens too (#109).
    "ai-agents", "ai-agents-made", "automations", "automations-setup" -> device == Device.TV
    // Registry plugins (#95): the owner's admin and the reader's Plugins page are not on a TV.
    "plugins-registry", "plugins-reader" -> device == Device.TV
    // A plugin's card on a book (#107): the TV's book page has no Details tab, so it shows the card under the chapters.
    "plugin-ui-book" -> device == Device.TV
    "plugin-ui-book-tv" -> device != Device.TV
    // A TV keeps no books of its own, so it has no toggle, mark or downloads (#93); it does say when the library is down.
    "offline-details", "offline-kept", "offline-covers", "offline-settings", "offline-comic" -> device == Device.TV
    // The admin is a browser's; a TV reads the list in Settings.
    "jobs-admin", "keys-admin", "keys-admin-made", "api-keys", "api-keys-made", "api-keys-list" -> device == Device.TV
    else -> false
}

internal class FakePlatform(override val device: Device, private val server: FakeServer, private val preview: String = "",
    /** "Show progress in the player" turned on, for the scenes that check the bar's label fits (#73). */
    private val progressLabel: Boolean = false) : Platform {
    override fun font(id: String, data: ByteArray, weight: Int, italic: Boolean): androidx.compose.ui.text.font.Font =
        androidx.compose.ui.text.platform.Font(id, data, androidx.compose.ui.text.font.FontWeight(weight),
            if (italic) androidx.compose.ui.text.font.FontStyle.Italic else androidx.compose.ui.text.font.FontStyle.Normal)
    override val noteProposer = proposerFor(preview)
    // Your fonts shows its Add button where a file can be picked (#144); other scenes keep the default.
    override val canPickFiles: Boolean get() = preview.startsWith("fonts")
    // The Playground and scenes stand in for an iPhone and iPad, whose back swipe the app runs itself (#102).
    override val swipesBack get() = device == Device.PHONE || device == Device.TABLET
    override fun accounts(server: String, reader: String): PersonalAccounts? {
        val notes = preview.startsWith("highlight-plan-")
        if (!(notes || preview.startsWith("account-") || preview == "intelligence")) return null
        sceneCheck(device != Device.TV)
        return object : PersonalAccounts {
            override val sampleOnly = notes
            override val supportsPlanModels = !notes
            override suspend fun preferPlanModel(slot: Int, choice: String): AccountResult {
                sceneCheck(slot == 0 && choice == "b".repeat(43))
                return AccountResult(AccountState.PLAN, Notice.MODEL_SAVED, preferredModel = "Birch")
            }
            private var warning = preview == "account-dismiss"
            override suspend fun acknowledgeRevocationWarning(provider: Provider, slot: Int): AccountResult {
                sceneCheck(warning && provider == Provider.CHATGPT && slot == 1)
                warning = false
                return perform(provider, AccountAction.STATUS, slot)
            }
            override val supported = if (notes) setOf(Provider.CHATGPT) else setOf(Provider.CHATGPT, Provider.OPENROUTER)
            private var revoked = false
            override suspend fun perform(provider: Provider, action: AccountAction, slot: Int): AccountResult {
                sceneCheck(provider in supported)
                if (preview.startsWith("account-leave")) {
                    if (action == AccountAction.REVOKE) {
                        sceneCheck(preview == "account-leave-back" && provider == Provider.CHATGPT && slot == 1)
                        revoked = true
                        return AccountResult(AccountState.SIGNED_OUT, Notice.REVOKED)
                    }
                    sceneCheck(action == AccountAction.STATUS)
                    if (provider == Provider.CHATGPT && slot == 1 && !revoked) return AccountResult(AccountState.PLAN)
                    if (preview != "account-leave-back") {
                        if (provider == Provider.OPENROUTER) return AccountResult(AccountState.SIGNED_OUT, Notice.LOCAL_ONLY)
                        if (slot == 2) return AccountResult(AccountState.EXPIRED, Notice.CHECK_CHATGPT)
                    }
                }
                if (notes) {
                    sceneCheck(action == AccountAction.STATUS)
                    return AccountResult(AccountState.PLAN, sample = AccountSample.NOTES_PLAN)
                }
                if (provider == Provider.CHATGPT) {
                    if (slot == 0 && preview.startsWith("account-model")) {
                        val missing = preview == "account-model-missing"
                        val selected = if (missing) "Willow" else "Atlas"
                        if (action == AccountAction.STATUS) return AccountResult(AccountState.PLAN, preferredModel = selected)
                        sceneCheck(action == AccountAction.LIST_MODELS)
                        if (preview == "account-model-limit") return AccountResult(AccountState.PLAN, Notice.MODEL_LIMIT)
                        val options = listOf(PlanModelRow("Atlas", "a".repeat(43), !missing),
                            PlanModelRow("Birch", "b".repeat(43)), PlanModelRow("Cedar", "c".repeat(43)))
                        return AccountResult(AccountState.PLAN, preferredModel = selected,
                            models = PlanModelMenu(options))
                    }
                    if (action == AccountAction.STATUS && slot == 1) when (preview) {
                        "account-review", "account-switch-large" -> return AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_CHATGPT)
                        "account-closing" -> return AccountResult(AccountState.EXPIRED, Notice.CHECK_CHATGPT)
                        "account-dismiss" -> if (warning) return AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_CHATGPT)
                        "account-expired" -> return AccountResult(AccountState.EXPIRED)
                        "account-switch", "account-uncertain" -> return AccountResult(AccountState.PLAN)
                    }
                    if (action == AccountAction.REVOKE && preview == "account-uncertain") {
                        sceneCheck(slot == 1)
                        return AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_CHATGPT)
                    }
                }
                if (provider == Provider.OPENROUTER && action == AccountAction.STATUS) when (preview) {
                    "account-review" -> return AccountResult(AccountState.SIGNED_OUT, Notice.LOCAL_ONLY)
                    "account-key-review" -> return AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_KEYS)
                }
                return when (action) {
                    AccountAction.CONNECT -> when {
                        provider == Provider.OPENROUTER -> AccountResult(AccountState.KEY)
                        preview == "account-identity" -> AccountResult(AccountState.IDENTITY)
                        else -> AccountResult(AccountState.PLAN, Notice.FIRST_PLAN)
                    }
                    AccountAction.REMOVE -> AccountResult(AccountState.SIGNED_OUT, Notice.LOCAL_ONLY)
                    AccountAction.REVOKE -> AccountResult(AccountState.SIGNED_OUT, Notice.REVOKED)
                    else -> AccountResult(AccountState.SIGNED_OUT)
                }
            }
        }
    }

    // A device that has been set up: past its first-run Welcome, as the prototype boards show it.
    override val store = MemoryStore().also {
        it.put("server", "https://books.example.com")
        it.put("welcomed", "1")
        if (progressLabel) it.put("appearance.v1", """{"playerProgress":true}""")
        if (preview in largeTextPreviews || preview == "talk-still") it.put("a11y.motion", "on")
        // Books kept on this device (#93): three the reader kept, and the one being read, kept automatically.
        if (preview == "offline-comic") {
            // Sky Harbor #1 kept whole, its pages drawn for this screen, read to page 2 without the server.
            val layout = kotlinx.serialization.json.Json { ignoreUnknownKeys = true }.decodeFromString(wordperch.client.PdfLayout.serializer(), FixtureComic.layout("sky"))
            val width = 1440
            val book = wordperch.client.SavedBook("75", "Sky Harbor #1", "WordPerch Fixtures", "e75",
                wordperch.client.ReadingManifest("e75", "x", "wp-comic-1", emptyList()), emptyMap(), 1765700000,
                wordperch.client.Checkpoint("comic-page-0002", 0, 1), layout = "comic", pages = layout, pageWidth = width,
                next = wordperch.client.ShelfBook("76", "Sky Harbor #2", "Comics"))
            it.put("file.book-75", kotlinx.serialization.json.Json.encodeToString(wordperch.client.SavedBook.serializer(), book))
            for (n in 1..layout.pages.size) it.put("file.page-75-$n", java.util.Base64.getEncoder().encodeToString(FixtureComic.page("sky", n, width)))
            it.put("saved.placesListed", "1")
            it.put("saved.books", kotlinx.serialization.json.Json.encodeToString(listOf(
                wordperch.client.SavedEntry("75", "Sky Harbor #1", "WordPerch Fixtures", "e75", 3_100_000, 1765700000, pages = layout.pages.size))))
        } else if (preview.startsWith("offline-") && preview != "offline-details") {
            fun kept(id: String, title: String, author: String, bytes: Long, automatic: Boolean = false, unsent: Boolean = false) =
                wordperch.client.SavedEntry(id, title, author, "ed-$id", bytes, 1765700000, placeUnsent = unsent, automatic = automatic)
            it.put("saved.placesListed", "1")
            it.put("saved.books", kotlinx.serialization.json.Json.encodeToString(listOf(
                kept("75", "Dune", "Frank Herbert", 2_400_000),
                kept("3174", "Piranesi", "Susanna Clarke", 860_000, unsent = true),
                kept("3062", "Station Eleven", "Emily St. John Mandel", 1_300_000),
                kept("2084", "Red Rising", "Pierce Brown", 210_000, automatic = true))))
        }
        if (server.noteConflict) {
            val edit = wordperch.client.WaitingNote("change", "75", "parallel",
                body = "He knows someone is there just by the sound. A small detail that changes the tension in the room.",
                expectedRevision = 1, conflict = true)
            it.put("notes.waiting.https://books.example.com.reader.7d0c1f7e-1f7a-4c39-9d76-5d1c2b9a4e11",
                kotlinx.serialization.json.Json.encodeToString(listOf(edit)))
        }
    }
    override val speaker = PreviewSpeaker()
    private val talkScript = when (preview) {
        "talk-ready", "talk-text", "talk-keys", "talk-end" -> wordperch.ui.screens.voice.VoiceScript()
        "talk-answering", "talk-still", "talk-leave" -> wordperch.ui.screens.voice.VoiceScript(holdAudio = true)
        "talk-dropped" -> wordperch.ui.screens.voice.VoiceScript(dropDuringAnswer = true)
        "talk-denied" -> wordperch.ui.screens.voice.VoiceScript(denyMicrophone = true)
        "talk-listening" -> wordperch.ui.screens.voice.VoiceScript(silent = true)
        else -> null
    }?.let { if (device == Device.TV) it.copy(audioDestination = "TV speakers",
        connectMillis = it.connectMillis / 4, stepMillis = it.stepMillis / 4, audioMillis = it.audioMillis / 4) else it }
    /** The simulated conversation service, for the talk scenes; no other scene offers Talk. */
    var simulated: wordperch.ui.screens.voice.SimulatedVoice? = null
    override fun voice(scope: CoroutineScope) = talkScript?.let { wordperch.ui.screens.voice.SimulatedVoice(scope, it).also { v -> simulated = v } }
    override val deviceName = "Living room TV"
    // Only the Details scene shows the original file to download (#124); real devices can download.
    override val canExport get() = preview == "book-details" || preview.startsWith("highlights")
    override fun openUrl(url: String) = Unit
    override val canBrowserSignIn get() = preview.startsWith("oidc-")
    override val canAdminister get() = preview in setOf("oidc-admin-permissions", "oidc-admin-invite", "oidc-admin-sign-in", "admin-offline-copies") || preview.startsWith("admin-containers-") || preview == "admin-opencode" || preview.startsWith("admin-libraries") || preview == "usage-admin" || preview == "plugins-registry" || preview == "admin-home" || preview == "admin-lending" || preview == "jobs-admin" || preview.startsWith("keys-admin") || preview.startsWith("setup-") || preview == "admin-setup"
    override fun client(server: String, cookies: StoredCookies) = WordPerchClient(server, cookies, this.server.client())
}

/**
 * Renders the kit sheets and every built screen. Arguments: the output folder, the fixture file,
 * and optionally a folder of cover images named by book id.
 */
fun main(args: Array<String>) {
    if (System.getenv("WP_CHAT_PREVIEW") in listOf("1", "motion", "paired", "study-motion", "explorer-motion", "brainstorm-motion", "reading", "reading-motion", "journeys")) {
        val directory = if (System.getenv("WP_CHAT_PREVIEW") == "journeys") "journeys" else "intelligence"
        return wordperch.ui.catalog.preview.renderReview(File(args[0], directory))
    }
    // A scene that hangs fails its shard after WP_SCENE_TIMEOUT seconds instead of holding the machine.
    val limit = (System.getenv("WP_SCENE_TIMEOUT")?.toLongOrNull() ?: 300L) * 1000
    val main = Thread.currentThread()
    Thread({
        while (true) {
            Thread.sleep(5_000)
            val (name, started) = currentScene ?: continue
            if (System.currentTimeMillis() - started < limit) continue
            System.err.println("$name took over ${limit / 1000} s; stopping this shard. Where it was:")
            main.stackTrace.take(40).forEach { System.err.println("    at $it") }
            // The UI thread's own place, when the scene waits on it.
            Thread.getAllStackTraces().filterKeys { it.name.startsWith("AWT-EventQueue") }.forEach { (thread, trace) ->
                System.err.println("  ${thread.name}:")
                trace.take(60).forEach { System.err.println("    at $it") }
            }
            Runtime.getRuntime().halt(3)
        }
    }, "scene-timeout").apply { isDaemon = true }.start()
    // A scene that throws stops the shard at once: the model's own threads would otherwise keep the JVM up.
    try { renderAll(args) } catch (e: Throwable) {
        System.err.println("${currentScene?.first ?: "The Playground"} failed:")
        e.printStackTrace()
        Runtime.getRuntime().halt(1)
    }
}

/** The scene rendering now and when it started, for the timeout. */
@Volatile private var currentScene: Pair<String, Long>? = null

private fun renderAll(args: Array<String>) {
    // A TV scene walks the remote through the screen, and each press settles for a while; Compose's test
    // runner otherwise stops a scene after kotlinx's default minute. Set before the first test starts.
    System.setProperty("kotlinx.coroutines.test.default_timeout", "3m")
    // English unless WP_LOCALE names another language (#139), whatever this computer's own language is.
    if (renderLocale == null) java.util.Locale.setDefault(java.util.Locale.US)
    val out = File((args.getOrNull(0) ?: "build/catalog") + (renderLocale?.let { "-$it" } ?: "")).apply { mkdirs() }
    val fixture = Fixture.load(File(args.getOrNull(1) ?: "design/fixtures/sample.json"))
    val covers = args.getOrNull(2)?.let(::File)?.takeIf { it.isDirectory }
    val only = System.getenv("WP_PARITY_ONLY")?.split(',')?.toSet()
    // WP_SHARD=i/n renders every nth scene starting at i, so renderParallel can run n of these at once.
    val shard = System.getenv("WP_SHARD")?.split('/')?.map(String::toInt)?.takeIf { it.size == 2 && it[1] > 0 }
    var scene = 0
    fun mine() = shard == null || scene++ % shard[1] == shard[0]
    val sample = fixture.copy(
        notes = listOf(FixtureNote("n3", "Who has the iron key?", "By the River", "Chapter 7",
            "Who has the iron key?\n\nMara left it with Jory.\n\n#flashcard")),
        books = fixture.books.map { if (it.id == fixture.current) it.copy(title = "By the River") else it },
    )
    fun serverFor(shot: Shot) = FakeServer(
        when {
            shot.key.startsWith("cited-") -> fixture.copy(readerText = listOf(
                if (shot.key == "cited-words") "Behind him the door opened. He paused." else "The door opened. He paused.",
                "Behind him the door opened.",
                "He looked up from the table."))
            shot.key in setOf("quiz-return", "quiz-results-return", "quiz-recap-return", "quiz-card-saved") ->
                fixture.copy(readerText = listOf(STUDY_DOOR_QUOTE) + fixture.readerText.drop(1))
            shot.key == "recap-setup-home" -> fixture.copy(notes = fixture.notes +
                FixtureNote("saved-recap", fixture.current, fixture.book(fixture.current).title, "Chapter 7",
                    "Duncan returns from the road, still carrying its dust.\n\nRecap of chapters 4–7, following Duncan\n\n#recap"))
            shot.key.startsWith("study-home") -> fixture.copy(notes = fixture.notes +
                FixtureNote("saved-recap", fixture.current, fixture.book(fixture.current).title, "Chapter 7",
                    "Paul recognizes the sound of a familiar step.\n\n#recap"))
            shot.key.startsWith("xray-") -> sample.copy(readerText = listOf("Mara left the old iron key with Jory by the river."))
            shot.key.startsWith("word-") -> sample.copy(readerText = listOf("The lantern hung above the door."))
            // Long words in Focus on a phone (#181): whole at the base size or within 70% of it, or split in two steps.
            shot.key == "focus-long" -> fixture.copy(readerText = listOf("Notwithstanding the weather, they sailed.") + fixture.readerText.drop(1))
            shot.key == "focus-long-2" -> fixture.copy(readerText = listOf("Responsibilities weighed on him that night.") + fixture.readerText.drop(1))
            shot.key == "focus-long-split" -> fixture.copy(readerText = listOf("Antidisestablishmentarianism was the word.") + fixture.readerText.drop(1))
            shot.key.startsWith("highlight-plan-") -> sample
            shot.key.startsWith("note-proposal") -> fixture.copy(notes = emptyList(),
                books = fixture.books.map { if (it.id == fixture.current) it.copy(title = PROPOSAL_BOOK) else it })
            else -> fixture
        },
        covers.takeUnless { shot.key.startsWith("highlight-plan-") }, shot.state, shot.signedIn,
        practice = shot.key.takeIf { it.startsWith("highlight-") },
        trial = shot.key == "connector", trialScreen = shot.key.takeIf { it.startsWith("plan-") },
        holdStudy = shot.key.endsWith("-preparing") || shot.key == "recap-stopped",
        blockedStudy = shot.key == "recap-blocked",
        uncheckedStudy = when (shot.key) {
            "explain-unchecked", "explain-unchecked-passages", "explain-unchecked-large" -> "explain"
            "recap-unchecked" -> "recap"; "quiz-unchecked", "quiz-unchecked-large" -> "quiz"; "study-malformed" -> "frame"; else -> null
        },
        quizFirst = when {
            shot.key.startsWith("quiz-truefalse") -> "TrueFalse"
            shot.key.startsWith("quiz-order") -> "Sequence"
            shot.key.startsWith("quiz-recall") -> "Recall"
            else -> null
        },
        shortQuiz = shot.key in setOf("quiz-short", "quiz-results-return", "quiz-recap-return", "quiz-card-saved"),
        companionFixture = shot.key.takeIf { it.startsWith("companion-") },
        activityFixture = shot.key == "activity",
        comic = when (shot.key) {
            "reader-comic", "reader-comic-display", "reader-comic-zoom" -> "sky:2"
            "reader-comic-spread" -> "sky:5"
            "reader-comic-end", "reader-comic-end-gap" -> "sky:10"
            "reader-manga" -> "lantern:4"
            "reader-manga-end" -> "lantern:5"
            else -> null
        },
        pdf = when {
            shot.key == "reader-pdf-scan" || shot.key == "reader-pdf-scan-press" -> "scanned"
            shot.key.startsWith("reader-pdf-") -> "text"
            else -> null
        },
        guideFixture = shot.key.takeIf { it in setOf("model-advice", "model-quality", "model-pin", "model-missing", "model-next-ask") },
        savedStudy = shot.key in setOf("saved-study", "saved-passage", "note-edit", "recap-setup-home") || shot.key.startsWith("study-home") || shot.key.startsWith("cited-"),
        recapScopes = shot.key.startsWith("recap-setup"),
        resumeStudy = shot.key.startsWith("study-home"),
        anchoredNote = shot.key.startsWith("note-anchored"),
        sampleCards = shot.key.startsWith("cards-") || shot.key.startsWith("study-home"),
        noteConflict = shot.key in setOf("note-conflict", "note-later", "note-conflict-under"),
        proposalFixture = shot.key.takeIf { it.startsWith("note-proposal") },
        inboxFixture = when (shot.key) { "inbox-loading" -> "hold"; "inbox-failed" -> "down"; "inbox-empty" -> "empty"; else -> null },
        oidcFixture = shot.key.startsWith("oidc-"),
        oidcScene = shot.key.takeIf { it.startsWith("oidc-") },
        curatedHome = shot.key.startsWith("home-curated"),
        homeAdmin = shot.key == "admin-home",
        householdFixture = when (shot.key) {
            "home-no-library" -> "no-library"; "sign-in-invite-expired" -> "invite-expired"; "sign-in-invite-other" -> "invite-other"; else -> null
        },
        setupFixture = when (shot.key) {
            "setup-welcome", "setup-walk", "finish-on-web" -> "new"
            "admin-setup" -> "admin"
            else -> shot.key.takeIf { it.startsWith("setup-") }?.removePrefix("setup-")
        },
        limitsFixture = shot.key.startsWith("limits-"),
        containersFixture = shot.key.takeIf { it.startsWith("admin-containers-") }?.removePrefix("admin-containers-")
            ?: "ready".takeIf { shot.key == "admin-opencode" },
        readerKeysFixture = shot.key == "admin-opencode",
        usageFixture = shot.key.takeIf { it.startsWith("usage-") }?.removePrefix("usage-"),
        aiFixture = shot.key.takeIf { it.startsWith("ai-") },
        pluginsFixture = shot.key.startsWith("plugins-"),
        pluginUiFixture = shot.key.startsWith("plugin-ui-"),
        shelvesFixture = shot.key.startsWith("shelf") || shot.key in setOf("shelves", "shelves-arrange", "home-shelves", "book-menu-collections"),
        hideMissing = shot.key == "series-gaps-hidden",
        comicGap = shot.key == "reader-comic-end-gap",
        seriesNote = shot.key == "home-curated-series-gap",
        offlineFixture = shot.key.takeIf { it.startsWith("offline-") || it == "admin-offline-copies" },
        longShelf = shot.key == "library-long",
        askFixture = when (shot.key) { "ask-waiting", "ask-stopped" -> "hold"; "ask-busy" -> "busy"; "xray-preparing" -> "xray-hold"; else -> null },
        loanFixture = shot.key.takeIf { it.startsWith("book-borrowed") || it == "book-lend" || it == "admin-lending" || it == "home-borrowed" },
        librariesFixture = shot.key.takeIf { it.startsWith("admin-libraries") }?.let { if (it == "admin-libraries-none") "none" else "list" },
        yourLibrariesFixture = shot.key.startsWith("your-libraries"),
        jobsFixture = shot.key.startsWith("jobs-"),
        keysAdmin = shot.key.startsWith("keys-admin"))
    // The live review: only the shots asked for, in every frame including phone landscape and the web.
    if (System.getenv("WP_LIVE") != null) {
        // Explicit portrait captures exercise the narrow split view without expanding every parity run.
        val frames = if (only?.any { it.startsWith("tablet-portrait-") } == true)
            liveFrames + ("tablet-portrait" to (Device.TABLET to Size(834, 1210))) else liveFrames
        for ((frame, ds) in frames) {
            val (device, size) = ds
            for (shot in shots) {
                if (only != null && shot.key !in only && "$frame-${shot.key}" !in only) continue
                if (device != Device.TV && (shot.key.startsWith("cited-") || shot.key.startsWith("inbox-"))) continue
                if (device == Device.TV && shot.key.startsWith("setup-") || device == Device.WEB && shot.key == "finish-on-web") continue
                if (device == Device.TV && shot.key.startsWith("setup-") || device == Device.WEB && shot.key == "finish-on-web") continue
            if (device == Device.TV && (shot.key.startsWith("oidc-") || shot.key.startsWith("admin-") || shot.key.startsWith("your-libraries") || shot.key.startsWith("word-") || shot.key.startsWith("highlight-") || shot.key.startsWith("plan-") || shot.key.startsWith("account-") || shot.key.startsWith("model-") || shot.key.startsWith("note-proposal") || shot.key.startsWith("accounts-") || shot.key in setOf("note-conflict", "note-later", "note-edit", "ask-return", "connector", "activity", "listen-sleep", "note-conflict-under", "settings-pick", "ai-chat-connect", "reader-select") || shot.key.startsWith("usage-") && shot.key != "usage-warning")) continue
                if (skipped(device, frame, shot.key)) continue
                if (!mine()) continue
                val server = serverFor(shot)
                renderScreen(out, "$frame-${shot.key}", size, server, shot) { scope -> AppModel(FakePlatform(device, server, shot.key), scope) }
            }
        }
        kotlin.system.exitProcess(0)
    }
    if (only == null && (shard == null || shard[0] == 0)) renderKitSheets(out)
    for ((device, size) in sizes) {
        for (shot in shots) {
            val name = "${device.name.lowercase()}-${shot.key}"
            if (only != null && shot.key !in only && name !in only) continue
            if (device != Device.TV && (shot.key.startsWith("cited-") || shot.key.startsWith("inbox-"))) continue
            if (device == Device.TV && (shot.key.startsWith("oidc-") || shot.key.startsWith("admin-") || shot.key.startsWith("your-libraries") || shot.key.startsWith("word-") || shot.key.startsWith("highlight-") || shot.key.startsWith("plan-") || shot.key.startsWith("account-") || shot.key.startsWith("model-") || shot.key.startsWith("note-proposal") || shot.key.startsWith("accounts-") || shot.key in setOf("note-conflict", "note-later", "note-edit", "ask-return", "connector", "activity", "listen-sleep", "note-conflict-under", "settings-pick", "ai-chat-connect", "reader-select") || shot.key.startsWith("usage-") && shot.key != "usage-warning")) continue
            if (skipped(device, device.name.lowercase(), shot.key)) continue
            if (!mine()) continue
            val server = serverFor(shot)
            val make = { scope: CoroutineScope -> AppModel(FakePlatform(device, server, shot.key), scope).also { m -> renderLocale?.let(m::languageFromServer) } }
            // In another language a scene that walks the screen by its words may not find them all; render the rest.
            if (renderLocale == null) renderScreen(out, name, size, server, shot, make = make)
            else try { renderScreen(out, name, size, server, shot, make = make) } catch (e: Throwable) {
                System.err.println("[$renderLocale] $name not rendered: ${e.message?.lineSequence()?.firstOrNull()}")
            }
        }
    }
    // The player at its narrowest (#73): 320 dp wide, upright and on its side, at 1.3× and 2× text, with
    // "Show progress in the player" off and on. No text on the bar or in its progress popover may wrap or be cut.
    for ((frame, size) in listOf("narrow" to Size(320, 693), "narrow-landscape" to Size(693, 320))) {
        for (scale in listOf(1.3f, 2f)) for (label in listOf(false, true)) for (shot in shots) {
            if (shot.key !in setOf("reader-controls", "reader-progress", "focus-paused", "listen")) continue
            val name = "phone-$frame-${shot.key}-x${(scale * 100).toInt()}" + if (label) "-label" else ""
            if (only != null && name !in only && "player-fit" !in only) continue
            if (!mine()) continue
            val server = serverFor(shot)
            renderScreen(out, name, size, server, shot, fontScale = scale, fit = true) { scope ->
                AppModel(FakePlatform(Device.PHONE, server, shot.key, progressLabel = label), scope)
            }
        }
    }
    // The selection menu (#211) at the smallest phones and up to the largest text: it never scrolls or cuts a label.
    for ((frame, size) in listOf("narrow" to Size(320, 693), "small" to Size(375, 667))) {
        for (scale in listOf(1f, 1.35f, 2f, 3f)) for (shot in shots) {
            if (shot.key != "reader-select") continue
            val name = "phone-$frame-${shot.key}-x${(scale * 100).toInt()}"
            if (only != null && name !in only && "select-fit" !in only) continue
            if (!mine()) continue
            val server = serverFor(shot)
            renderScreen(out, name, size, server, shot, fontScale = scale) { scope -> AppModel(FakePlatform(Device.PHONE, server, shot.key), scope) }
        }
    }
    kotlin.system.exitProcess(0)
}

@OptIn(ExperimentalTestApi::class)
private fun renderScreen(out: File, name: String, size: Size, server: FakeServer, shot: Shot,
    /** A text size of its own, and whether every player text must then keep to one whole line (#73). */
    fontScale: Float? = null, fit: Boolean = false, make: (CoroutineScope) -> AppModel) {
    currentScene = name to System.currentTimeMillis()
    runDesktopComposeUiTest(size.width, size.height) {
        // The model runs on the composition's scope, so its work advances with the test clock.
        var made: AppModel? = null
        // Each text cut short, for the translation review (#139).
        val cut = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()
        setContent {
            val scope = androidx.compose.runtime.rememberCoroutineScope()
            val model = androidx.compose.runtime.remember { make(scope).also { made = it } }
            androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalSafeInsets provides safeArea(size),
                wordperch.ui.kit.LocalTextOverflow provides { text: String -> cut.add(text) }) {
                val scale = fontScale ?: if (shot.key in largeTextPreviews) 1.35f else null
                if (scale != null) {
                    androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalDensity provides Density(1f, scale)) {
                        PreviewApp(model)
                    }
                } else PreviewApp(model)
            }
        }
        val model = made!!
        waitUntil(timeoutMillis = 20_000) { !model.starting || shot.state == ServerState.SLOW }
        if (shot.state == ServerState.SLOW) Thread.sleep(600)
        // Start-up against a server that fails at once ends inside the first frame, and that change
        // is not redrawn here: run it again from the UI thread so the screen after start-up composes.
        if (shot.state == ServerState.UNREACHABLE || !shot.signedIn) {
            runOnUiThread { model.retry() }
            mainClock.advanceTimeBy(100)
            waitForIdle()
        }
        runOnUiThread {
            // Re-post the launch route from the UI thread: in this harness the first route change,
            // made while starting, does not always schedule a redraw.
            androidx.compose.runtime.snapshots.Snapshot.withMutableSnapshot {
                model.stack.add(model.stack.removeAt(model.stack.lastIndex))
            }
            shot.steps(model)
        }
        // Screens load through coroutines that run as the test clock moves: advance it until the
        // fake server has been quiet for a while, so requests finished and covers decoded.
        var calm = 0
        val deadline = System.currentTimeMillis() + (if (model.isTv) 5500 else 20_000)
        while (System.currentTimeMillis() < deadline && calm < 12) {
            // The model writes state from background coroutines; publish those writes to the UI.
            androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
            mainClock.advanceTimeBy(100)
            waitForIdle()
            Thread.sleep(40)
            calm = if (server.quiet()) calm + 1 else 0
        }
        // Lazy lists lay out items that arrived late on a later frame: publish and draw a few more before capturing.
        repeat(if (model.isTv) 2 else 6) {
            androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
            mainClock.advanceTimeBy(if (model.isTv) 120 else 250)
            waitForIdle()
        }
        val device = when (size.width) { 402, 874 -> "phone"; 834, 1194 -> "tablet"; 1440 -> "web"; else -> "tv" }
        shot.type[device]?.let { text ->
            // Through the accessibility action, as voice input would: it works on fields that only
            // take text that way (the TV's letter-grid search) as well as on ordinary ones.
            onAllNodes(androidx.compose.ui.test.hasSetTextAction()).onFirst()
                .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.SetText) { it(androidx.compose.ui.text.AnnotatedString(text)) }
            var quiet = 0
            val until = System.currentTimeMillis() + 20_000
            while (System.currentTimeMillis() < until && quiet < 12) {
                androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                mainClock.advanceTimeBy(100)
                waitForIdle()
                Thread.sleep(40)
                quiet = if (server.quiet()) quiet + 1 else 0
            }
            mainClock.advanceTimeBy(1500)
            waitForIdle()
        }
        // Entering either playback mode waits for an explicit Play action.
        if (shot.key in setOf("focus", "focus-paused", "focus-menu", "listen")) {
            onAllNodes(hasContentDescriptionL("Play")).onFirst().assertExists()
        }
        shot.tap?.let { (fx, fy) ->
            if (model.isTv) onRoot().performKeyInput { pressKey(Key.Enter) }
            else onRoot().performTouchInput { click(androidx.compose.ui.geometry.Offset(width * fx, height * fy)) }
            mainClock.advanceTimeBy(if (model.isTv) 380 else 1000)
            waitForIdle()
        }
        // The last page turned on to the end of the issue: the right side for a comic, the left for a manga (#125).
        if (shot.key in setOf("reader-comic-end", "reader-manga-end", "reader-comic-end-gap")) {
            val manga = shot.key == "reader-manga-end"
            if (model.isTv) onRoot().performKeyInput { pressKey(if (manga) Key.DirectionLeft else Key.DirectionRight) }
            else onRoot().performTouchInput { click(androidx.compose.ui.geometry.Offset(width * (if (manga) 0.08f else 0.92f), height * 0.5f)) }
            mainClock.advanceTimeBy(1500)
            waitForIdle()
        }
        // A long press on a PDF's first page, then a drag along its second line (#124).
        if (shot.key in setOf("reader-pdf-choose", "reader-pdf-scan-press")) {
            val choose = shot.key == "reader-pdf-choose"
            val page = onAllNodes(hasContentDescriptionL("Page 1 of", substring = true)).onFirst().fetchSemanticsNode().boundsInRoot
            // The page runs on below the screen: its height is its width at US Letter's proportions.
            val y = page.top + page.width * 792f / 612f * (if (choose) 0.127f else 0.3f)
            onRoot().performTouchInput { down(androidx.compose.ui.geometry.Offset(page.left + page.width * 0.17f, y)) }
            mainClock.advanceTimeBy(900)
            onRoot().performTouchInput {
                if (choose) moveTo(androidx.compose.ui.geometry.Offset(page.left + page.width * 0.3f, y))
                up()
            }
            mainClock.advanceTimeBy(600)
            waitForIdle()
        }
        // Single-pane Notes needs a selection first, including on portrait tablets. Settings' "Explain" is a feature row, not a note action.
        if ("Explain" in shot.clicks && !shot.key.startsWith("model-") && onAllNodes(hasTextL("Explain")).fetchSemanticsNodes().isEmpty()) {
            val title = if (shot.key.startsWith("highlight-plan-")) "Who has the iron key?"
                else "Why does Paul trust Duncan without testing him?"
            onAllNodes(hasTextL(title)).onFirst().performClick()
            mainClock.advanceTimeBy(800)
            waitForIdle()
        }
        if (shot.key == "quiz-short") {
            onAllNodes(hasTextL("1 question")).onFirst().assertIsDisplayed()
            onAllNodes(hasContentDescriptionL("Up to 5 questions")).onFirst().assertDoesNotExist()
        }
        if (shot.key in setOf("quiz", "quiz-short") && model.isTv) {
            onAllNodes(hasTextL("His voice")).onFirst().assertIsFocused()
        }
        for (label in shot.clicks) {
            // The model menu is a lazy list: a row below the fold isn't composed until the list scrolls to it (#241).
            if (shot.key.startsWith("chat-") && onAllNodes(hasTextL(label) or hasContentDescriptionL(label)).fetchSemanticsNodes().isEmpty()) {
                runCatching {
                    onNode(androidx.compose.ui.test.hasScrollToNodeAction() and
                        androidx.compose.ui.test.hasAnyAncestor(androidx.compose.ui.test.hasTestTag(wordperch.ui.screens.ai.MODEL_MENU_TAG)))
                        .performScrollToNode(hasTextL(label) or hasContentDescriptionL(label))
                }
                mainClock.advanceTimeBy(500)
                waitForIdle()
            }
            if (model.isTv && label == "Request sample") {
                onRoot().performKeyInput { pressKey(Key.DirectionRight) }
                mainClock.advanceTimeBy(450)
                onAllNodes(hasTextL(label)).onFirst().assertIsFocused()
                onRoot().performKeyInput { pressKey(Key.Enter) }
            } else if (model.isTv && label == "Cancel request" && shot.key == "companion-stop") {
                onAllNodes(hasTextL(label)).onFirst().assertIsFocused()
                onRoot().performKeyInput { pressKey(Key.Enter) }
            } else if (!model.isTv && (label in setOf("Compare", "Compare with Gemma 3") || shot.key in setOf("automations", "automations-setup", "plugin-ui-settings", "plugin-ui-settings-changed"))) {
                // In a short frame these sit below the fold (the lenses, or the 48 dp settings rows); a reader scrolls to them first.
                val row = onAllNodes(hasTextL(label) or hasContentDescriptionL(label)).onFirst()
                runCatching { row.performScrollTo() }
                mainClock.advanceTimeBy(500)
                row.performClick()
            } else if (model.isTv && label == "Compare with Gemma 3") {
                onAllNodes(hasTextL(label)).onFirst().assertIsFocused()
                onRoot().performKeyInput { pressKey(Key.Enter) }
            } else if (label == "Request sample" || label in setOf("Save explanation", "Saved explanation") ||
                shot.key == "saved-passage" || shot.key.startsWith("cited-") || shot.key.startsWith("highlight-") && label != "Explain") {
                val row = onAllNodes(hasTextL(label)).onFirst()
                row.performScrollTo()
                mainClock.advanceTimeBy(500)
                row.assertIsDisplayed().performSemanticsAction(SemanticsActions.OnClick)
            } else if (shot.key == "shelves") {
                // A TV shows Shelves once the reader's shelves have arrived (#135): wait for them, then pick it.
                val chip = hasContentDescriptionL(label) or hasTextL(label)
                repeat(40) {
                    if (onAllNodes(chip).fetchSemanticsNodes().isNotEmpty()) return@repeat
                    Thread.sleep(30)
                    androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                    mainClock.advanceTimeBy(100)
                    waitForIdle()
                }
                val row = onAllNodes(chip).onFirst()
                runCatching { row.performScrollTo() }
                mainClock.advanceTimeBy(300)
                row.performSemanticsAction(SemanticsActions.OnClick)
            } else if (shot.key.startsWith("ai-") || shot.key.startsWith("api-keys")) {
                val row = onAllNodes(hasTextL(label)).onFirst()
                // Rows scroll into view; the sheet's own buttons are already there.
                runCatching { row.performScrollTo() }
                mainClock.advanceTimeBy(500)
                row.assertIsDisplayed().performSemanticsAction(SemanticsActions.OnClick)
                // The sheet asks the server how the sign-in stands every 3 seconds; let one answer arrive.
                if (shot.key in setOf("ai-done", "ai-expired", "ai-refused", "ai-cancelled")) repeat(30) {
                    Thread.sleep(30)
                    androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                    mainClock.advanceTimeBy(100)
                    waitForIdle()
                }
            } else if (shot.key == "word-translate" && label == "Spanish" || shot.key.startsWith("plan-") || shot.key.startsWith("account-") || shot.key.startsWith("model-") || shot.key in setOf("book-confirm", "book-report", "activity", "connector", "plugin-ui-book-tv") || shot.key == "usage-activity") {
                val row = onAllNodes(hasTextL(label)).onFirst()
                val fixedAction = shot.key.startsWith("account-leave") &&
                    label in listOf("Back to accounts", "Cancel", "Review deletion", "Continue")
                if (!fixedAction && (shot.key == "model-next-ask" || label !in listOf("Gemma 3", "Sample B", "Got it"))) {
                    row.performScrollTo()
                }
                mainClock.advanceTimeBy(600)
                row.assertIsDisplayed().performSemanticsAction(SemanticsActions.OnClick)
            } else if (model.isTv && shot.key in setOf("reader-pdf-display", "reader-comic-display")) {
                // On a PDF's pages, Down opens Display (#124).
                onRoot().performKeyInput { pressKey(Key.DirectionDown) }
            } else if (model.isTv && label in setOf("Display", "Layout", "More", "Settings")) {
                val (key, steps) = when (label) {
                    "Display" -> Key.DirectionRight to 4
                    "More" -> Key.DirectionRight to 3
                    "Layout" -> Key.DirectionDown to 3
                    else -> Key.DirectionRight to 3
                }
                repeat(steps) {
                    onRoot().performKeyInput { pressKey(key) }
                    mainClock.advanceTimeBy(80)
                }
                onAllNodes(hasContentDescriptionL(label) or hasTextL(label))
                    .onFirst().assertIsFocused()
                onRoot().performKeyInput { pressKey(Key.Enter) }
            } else onAllNodes(hasContentDescriptionL(label) or hasTextL(label)).onFirst()
                // A row further down a long page, such as a book in Your reading's history or a plugin's page under
                // Library and server's other groups, is scrolled to first.
                .also { if (shot.key.startsWith("reading-stats") || shot.key.startsWith("fonts") || shot.key.startsWith("plugin-ui-settings"))
                    it.performScrollTo() }.performClick()
            mainClock.advanceTimeBy(if (model.isTv) 300 else 1000)
            waitForIdle()
            if (shot.key.startsWith("companion-")) {
                repeat(12) {
                    Thread.sleep(40)
                    androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                    mainClock.advanceTimeBy(250)
                    waitForIdle()
                }
                if (label == "Cancel request") {
                    if (model.isTv) onAllNodes(hasTextL("Intelligence")).onFirst().assertIsFocused()
                    sceneCheck(onAllNodes(hasTextL("Cancel request")).fetchSemanticsNodes().isEmpty())
                    continue
                }
                val expected = if (shot.key == "companion-result") "Done" else "Cancel request"
                val button = onAllNodes(hasTextL(expected)).onFirst()
                button.assertIsDisplayed()
                if (model.isTv) button.assertIsFocused()
            } else if (shot.key.startsWith("compare-") || shot.key.startsWith("highlight-")) {
                Thread.sleep(100)
                androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                mainClock.advanceTimeBy(270)
                waitForIdle()
            } else if (shot.key.startsWith("cited-") || shot.key.startsWith("xray-") || shot.key.startsWith("word-") || shot.key.startsWith("plan-") || shot.key.startsWith("account-") || shot.key.startsWith("model-") || shot.key.startsWith("usage-") || shot.key in setOf("activity", "connector", "recap-stopped", "explain-preparing", "cards-prompt", "cards-done", "explain-saved", "saved-study", "saved-passage")) {
                repeat(8) {
                    Thread.sleep(40)
                    androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                    mainClock.advanceTimeBy(100)
                    waitForIdle()
                }
            }
        }
        // A row further down a list, scrolled into view without tapping it.
        shot.scrollTo?.let { label ->
            if (shot.key.startsWith("chat-")) runCatching {
                onNode(androidx.compose.ui.test.hasScrollToNodeAction() and
                    androidx.compose.ui.test.hasAnyAncestor(androidx.compose.ui.test.hasTestTag(wordperch.ui.screens.ai.MODEL_MENU_TAG)))
                    .performScrollToNode(hasTextL(label))
            }
            onAllNodes(hasTextL(label)).onFirst().performScrollTo()
            mainClock.advanceTimeBy(500)
        }
        // A missing volume takes the remote's focus like a cover, and Select on it opens nothing (#136).
        if (shot.key == "series-gaps" && model.isTv) {
            val gap = onAllNodes(hasContentDescriptionL("Book 3, not in your library")).onFirst()
            gap.performSemanticsAction(SemanticsActions.RequestFocus)
            mainClock.advanceTimeBy(400)
            gap.assertIsFocused()
            val before = model.route
            onRoot().performKeyInput { pressKey(Key.Enter) }
            mainClock.advanceTimeBy(400)
            sceneCheck(model.route == before) { "$name: a missing volume should open nothing" }
        }
        // The row's note sits under its covers (#136): bring the whole row up, by focus on a TV and a swipe elsewhere.
        if (shot.key == "home-curated-series-gap") {
            // Leviathan Wakes is the row's first book, the one with the note; Recently added's copy comes before it.
            if (model.isTv) onAllNodes(hasContentDescriptionL("Leviathan Wakes")).onLast()
                .performSemanticsAction(SemanticsActions.RequestFocus)
            else onRoot().performTouchInput { swipeUp(startY = height * 0.8f, endY = height * 0.45f) }
            mainClock.advanceTimeBy(800)
            waitForIdle()
        }
        fun visible(label: String) = onAllNodes(hasContentDescriptionL(label) or
            hasTextL(label)).onFirst().assertIsDisplayed()
        fun shown(label: String) = onAllNodes(hasTextL(label, substring = true)).onFirst().also {
            // Only inside a scrolling list; a short sheet shows everything at once.
            runCatching { it.performScrollTo() }
            mainClock.advanceTimeBy(300)
            waitForIdle()
        }.assertIsDisplayed()
        if (shot.key in setOf("recap-people", "recap-people-large", "explain-people")) {
            if (shot.key in largeTextPreviews) sceneCheck(model.reduceMotion)
            for (label in listOf("People", "Later passage")) {
                val item = onAllNodes(hasTextL(label) or
                    hasContentDescriptionL(label)).onFirst()
                item.performScrollTo()
                if (model.isTv) item.performSemanticsAction(SemanticsActions.RequestFocus)
                mainClock.advanceTimeBy(450)
                waitForIdle()
                item.assertIsDisplayed()
                if (model.isTv) {
                    item.assertIsFocused()
                    onRoot().performKeyInput { pressKey(Key.Enter) }
                } else item.performSemanticsAction(SemanticsActions.OnClick)
                mainClock.advanceTimeBy(500)
                waitForIdle()
            }
            if (model.isTv) {
                for (label in listOf("Earlier passage", "Later passage")) {
                    visible(label).assertIsFocused()
                    onRoot().performKeyInput { pressKey(Key.Enter) }
                    mainClock.advanceTimeBy(500)
                    waitForIdle()
                }
                visible("Earlier passage").assertIsFocused()
            }
            onAllNodes(hasTextL("Passage 2 of 2")).onFirst().assertExists()
            val quote = onAllNodes(hasTextL(STUDY_DOOR_QUOTE)).onFirst()
            quote.performScrollTo()
            mainClock.advanceTimeBy(400)
            quote.assertIsDisplayed()
        }
        if (shot.key == "recap-paused" || shot.key == "explain-paused" || shot.key == "quiz-recap-return") {
            val title = if (shot.key == "explain-paused") "explanation" else "recap"
            fun button(label: String) = onAllNodes(hasContentDescriptionL(label)).onFirst()
            fun press(action: String) {
                val control = button("$action $title")
                if (action == "Listen to") {
                    control.performScrollTo()
                    if (model.isTv) control.performSemanticsAction(SemanticsActions.RequestFocus)
                    mainClock.advanceTimeBy(360)
                    waitForIdle()
                }
                control.assertIsDisplayed()
                if (model.isTv) {
                    control.assertIsFocused()
                    onRoot().performKeyInput { pressKey(Key.Enter) }
                } else control.performClick()
                mainClock.advanceTimeBy(150)
                waitForIdle()
            }
            press("Listen to")
            Thread.sleep(430)
            androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
            mainClock.advanceTimeBy(100)
            press("Pause")
            val paused = visible("Resume $title")
            if (model.isTv) paused.assertIsFocused()
            visible("Change narration speed")
            if (model.isTv && shot.key == "explain-paused") {
                val tab = visible("Explain").fetchSemanticsNode().boundsInRoot
                val lens = visible("Meaning").fetchSemanticsNode().boundsInRoot
                sceneCheck(lens.top > tab.bottom + 12f) { "Explain options tucked under the tabs: $tab, $lens" }
            }
        }
        if (device == "tablet" && shot.key == "intelligence") {
            // A control's own size, not the slice left showing: the sidebar scrolls once it has more sections than fit.
            fun target(label: String): androidx.compose.ui.geometry.Rect {
                val text = hasTextL(label)
                val node = onAllNodes(androidx.compose.ui.test.hasClickAction() and
                    (text or androidx.compose.ui.test.hasAnyDescendant(text)))
                    .onFirst().assertIsDisplayed().fetchSemanticsNode()
                return androidx.compose.ui.geometry.Rect(node.positionInRoot, node.size.toSize())
            }
            val sidebar = target("Connected accounts")
            val account = target("ChatGPT")
            sceneCheck(sidebar.height >= 44 && account.height >= 44) { "Small account controls: $sidebar, $account" }
            sceneCheck(account.right <= size.width - 40 && sidebar.left >= 40) { "Missing Settings margins: $sidebar, $account" }
        }
        val tapQuiz = setOf("quiz-feedback", "quiz-right", "quiz-feedback-large", "quiz-truefalse", "quiz-truefalse-answer",
            "quiz-order", "quiz-order-checked", "quiz-recall", "quiz-recall-typing", "quiz-recall-graded")
        if (shot.key in tapQuiz) {
            fun settle() {
                repeat(if (model.isTv) 4 else 8) {
                    Thread.sleep(40)
                    androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                    mainClock.advanceTimeBy(if (model.isTv) 70 else 125)
                    waitForIdle()
                }
            }
            fun node(label: String) = onAllNodes(hasTextL(label)).onFirst()
            fun choose(label: String) {
                val row = node(label)
                row.performScrollTo()
                mainClock.advanceTimeBy(if (model.isTv) 80 else 400)
                row.assertIsDisplayed().performSemanticsAction(SemanticsActions.OnClick)
                settle()
            }
            fun state(label: String, expected: String) {
                val tile = onAllNodes(hasTextL(label).and(
                    androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(SemanticsProperties.StateDescription))).onFirst()
                tile.assert(androidx.compose.ui.test.SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, expected))
            }
            fun continues() {
                node("Continue").assertExists()
                if (model.isTv) node("Continue").assertIsFocused()
            }
            val road = "Duncan came in from the road, leaving a trail of dust across the floor."
            settle()
            when (shot.key) {
                "quiz-feedback", "quiz-feedback-large" -> {
                    choose("His voice")
                    node("Not quite").assertExists()
                    state("His stride", "Answer")
                    state("His voice", "Your answer, not correct")
                    node("From Chapter 7").assertExists()
                    continues()
                }
                "quiz-right" -> {
                    choose("His stride")
                    node("Correct").assertExists()
                    state("His stride", "Your answer")
                    continues()
                }
                "quiz-truefalse" -> {
                    node("Yes").assertExists(); node("No").assertExists()
                    val yes = node("Yes").fetchSemanticsNode().boundsInRoot
                    val no = node("No").fetchSemanticsNode().boundsInRoot
                    sceneCheck(yes.right <= no.left && kotlin.math.abs(yes.top - no.top) < 2f) { "True or false tiles are not side by side: $yes, $no" }
                    sceneCheck(yes.height >= (if (model.isTv) 96f else 72f) * density.density - 1) { "Small true or false tiles: $yes" }
                    if (model.isTv) node("Yes").assertIsFocused()
                }
                "quiz-truefalse-answer" -> {
                    choose("No")
                    node("Correct").assertExists()
                    node("This passage comes from Chapter 7.").assertExists()
                    continues()
                }
                "quiz-order" -> {
                    choose(road)
                    state(road, "Selected")
                    node("Check order").assertIsNotEnabled()
                    node("Clear").assertIsEnabled()
                }
                "quiz-order-checked" -> {
                    choose(road)
                    choose(STUDY_DOOR_QUOTE)
                    choose("Check order")
                    node("Correct").assertExists()
                    continues()
                }
                "quiz-recall" -> {
                    node("Reveal answer").assertExists()
                    onAllNodes(hasTextL("Your answer")).assertCountEquals(0)
                    onAllNodes(hasTextL("Type an answer")).assertCountEquals(if (model.isTv) 0 else 1)
                    if (model.isTv) node("Reveal answer").assertIsFocused()
                }
                "quiz-recall-typing" -> if (!model.isTv) {
                    choose("Type an answer")
                    node("Your answer").assertExists()
                    node("Reveal answer").assertExists()
                }
                "quiz-recall-graded" -> {
                    choose("Reveal answer")
                    if (model.isTv) node("Got it").assertIsFocused()
                    choose("Got it")
                    node("Remembered").assertExists()
                    node("A trail of dust.").assertExists()
                    continues()
                }
            }
            sceneCheck(server.log.count { it.endsWith("/intelligence/run") } == 1) { server.log }
        }
        if (shot.key == "quiz-card-saved") {
            fun settle() {
                repeat(if (model.isTv) 4 else 8) {
                    Thread.sleep(40)
                    androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                    mainClock.advanceTimeBy(if (model.isTv) 70 else 125)
                    waitForIdle()
                }
            }
            fun choose(label: String) {
                val row = onAllNodes(hasTextL(label)).onFirst()
                row.performScrollTo()
                mainClock.advanceTimeBy(if (model.isTv) 80 else 400)
                row.assertIsDisplayed().performSemanticsAction(SemanticsActions.OnClick)
                settle()
            }
            choose("His voice")
            // A paired TV reads the reader's notes but writes none, so it offers no flashcard.
            if (!model.isTv) choose("Make flashcard")
            choose("See results")
            onAllNodes(hasTextL("0 of 1")).onFirst().assertExists()
            if (model.isTv) {
                onAllNodes(hasTextL("Make flashcard")).assertCountEquals(0)
                sceneCheck(server.addedNotes.isEmpty()) { server.addedNotes }
            } else {
                onAllNodes(hasTextL("Make flashcard")).assertCountEquals(0)
                onAllNodes(hasTextL("Flashcard saved")).onFirst().performScrollTo().assertIsDisplayed()
                sceneCheck(server.addedNotes.size == 1) { server.addedNotes }
            }
            sceneCheck(server.log.count { it.endsWith("/intelligence/run") } == 1) { server.log }
        }
        if (shot.key in setOf("quiz-return", "quiz-results-return", "quiz-recap-return")) {
            val fromStory = shot.key == "quiz-recap-return"
            val results = shot.key != "quiz-return"
            fun settle() {
                repeat(if (model.isTv) 4 else 8) {
                    Thread.sleep(40)
                    androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                    mainClock.advanceTimeBy(if (model.isTv) 70 else 125)
                    waitForIdle()
                }
            }
            fun choose(label: String) {
                val row = onAllNodes(hasTextL(label)).onFirst()
                row.performScrollTo()
                mainClock.advanceTimeBy(if (model.isTv) 80 else 400)
                row.assertIsDisplayed().performSemanticsAction(SemanticsActions.OnClick)
                settle()
            }
            if (fromStory) choose("Quiz me")
            choose("His voice")
            if (results) choose("See results")
            choose("Chapter 7")
            sceneCheck(model.route is Route.Reader)
            if (model.isTv) onNode(androidx.compose.ui.test.SemanticsMatcher.expectValue(
                SemanticsProperties.StateDescription, "Cited passage")).assertIsDisplayed()
            runOnUiThread { sceneCheck(model.back()) }
            settle()
            val focus = if (results) "Done" else "Continue"
            if (model.isTv) onAllNodes(hasTextL(focus)).onFirst().assertIsFocused()
            onAllNodes(hasTextL(if (results) "0 of 1" else "Not quite")).onFirst().assertExists()
            if (fromStory) {
                choose("Done")
                onAllNodes(hasTextL("Quiz me")).onFirst().assertExists()
                onAllNodes(hasContentDescriptionL("Resume recap")).onFirst().assertExists()
            }
            val expected = if (fromStory) 2 else 1
            for (action in listOf("prepare", "run", "restore")) {
                sceneCheck(server.log.count { it.endsWith("/intelligence/$action") } == expected) { server.log }
            }
        }
        if (shot.key.startsWith("highlight-")) {
            val stage = when (shot.key) {
                "highlight-plan-models" -> "Choose a model"
                "highlight-plan-limit" -> "Plan limit reached"
                "highlight-confirm", "highlight-plan-review" -> "Explain this highlight?"
                "highlight-pending", "highlight-plan-pending" -> "Waiting for approval"
                "highlight-answer", "highlight-plan-answer" -> "Your explanation"
                "highlight-declined" -> "Request ended"
                else -> "Saved to Notes"
            }
            visible(stage)
            if (size.width == 874) {
                val action = when (shot.key) {
                    "highlight-plan-models" -> "Sample B"
                    "highlight-plan-limit" -> "Manage usage"
                    "highlight-confirm", "highlight-plan-review" -> "Send for approval"
                    "highlight-pending", "highlight-plan-pending" -> "Stop"
                    "highlight-answer", "highlight-plan-answer" -> "Save to Notes"
                    "highlight-saved" -> "Saved to Notes"
                    else -> "Done"
                }
                val bounds = onAllNodes(hasTextL(action)).onFirst().fetchSemanticsNode().boundsInRoot
                sceneCheck(bounds.bottom <= size.height - 21 && bounds.top >= 0) { "$action is outside the landscape safe area" }
            }
            sceneCheck(server.log.count { it.endsWith("intelligence/run") } == if ("Send for approval" in shot.clicks) 2 else 1)
            sceneCheck(server.log.count { it.endsWith("intelligence/save") } == if (shot.key == "highlight-saved") 1 else 0)
        }
        if (shot.key == "sign-in" && !model.isTv) {
            fun field(label: String) = onAllNodes(hasTextL(label)).onFirst().fetchSemanticsNode().boundsInRoot
            val title = field("Sign in to your library")
            val change = field("Change")
            val username = field("Username")
            val password = field("Password")
            val submit = field("Sign in")
            sceneCheck(listOf(title, change, username, password, submit).all { it.width > 0 && it.height > 0 && it.bottom <= size.height })
            sceneCheck(change.top >= title.bottom && password.top >= username.bottom && submit.top >= password.bottom)
            if (size.height < 540) {
                val invitation = field("I have an invitation code")
                sceneCheck(change.right < username.left && invitation.left < username.left && invitation.top >= change.bottom)
            }
        }
        if (shot.key == "explain" && model.isTv)
            onAllNodes(hasTextL("My computer")).onFirst().assertDoesNotExist()
        if (shot.key == "compare-pick") onAllNodes(hasTextL("Compare with Gemma 3")).onFirst().assertExists()
        if (shot.key == "compare-recap" || shot.key == "compare-explain") {
            onAllNodes(hasTextL("Gemma 3")).onFirst().assertExists()
            onAllNodes(hasTextL("Qwen 2.5")).onFirst().assertExists()
            onAllNodes(hasTextL("No charge", substring = true)).onFirst().assertExists()
            if (model.isTv) onAllNodes(hasTextL("Done")).onFirst().assertIsFocused()
        }
        // #31: every wait shows a Stop, says what's happening, and is read out; a refusal says why in plain words.
        val announced = androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(SemanticsProperties.LiveRegion)
        if (shot.key == "ask-waiting" || shot.key == "xray-preparing") {
            // Let the focused Stop draw its lit state before the frame is captured.
            mainClock.advanceTimeBy(300)
            waitForIdle()
            val stop = onAllNodes(hasTextL("Stop")).onFirst().assertIsDisplayed()
            if (model.isTv) {
                stop.assertIsFocused()
                // Focused is not enough: the remote's place must show. A lit TV button fills white.
                val box = stop.fetchSemanticsNode().boundsInRoot
                val rgb = onRoot().captureToImage().toAwtImage().getRGB((box.left + 8).toInt(), box.center.y.toInt())
                sceneCheck((rgb shr 16 and 255) > 200 && (rgb and 255) > 200) { "$name: Stop has focus but isn't drawn lit" }
            }
            val wait = if (shot.key == "ask-waiting") "Finding passages…" else "Preparing a description…"
            onAllNodes(hasTextL(wait) and announced).onFirst().assertExists()
        }
        if (shot.key == "ask-stopped") {
            onAllNodes(hasTextL("Finding passages…")).onFirst().assertDoesNotExist()
            onAllNodes(hasTextL("Stopped.", substring = true)).onFirst().assertExists()
            sceneCheck(server.log.count { it.endsWith("/ask") } == 1)
        }
        if (shot.key == "ask-busy")
            onAllNodes(hasTextL("busy with another request", substring = true) and announced).onFirst().assertExists()
        if (shot.key.startsWith("xray-") && shot.key != "xray-preparing") {
            val generated = shot.key == "xray-description"
            val button = visible(if (!generated) "Describe" else if (device == "phone") "Ask" else "Ask about them")
            if (model.isTv) button.assertIsFocused()
            sceneCheck(server.log.count { it.endsWith("/xray/person") } == if (generated) 2 else 1)
            if (generated) visible("Mara left her key with Jory.")
        }
        if (shot.key.startsWith("word-")) {
            val translation = shot.key == "word-translate"
            visible(if (translation) "farol" else "A light with a protective case.")
            visible("Save word")
            sceneCheck(server.log.count { it.endsWith("/word") } == if (translation) 2 else 1)
        }
        if (shot.key.startsWith("cited-")) {
            val quote = "Behind him the door opened."
            val cited = androidx.compose.ui.test.SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, "Cited passage")
            visible("Select for controls")
            if (shot.key == "cited-words") {
                val marked = onNode(cited).assertIsDisplayed().fetchSemanticsNode().config[SemanticsProperties.Text].single()
                sceneCheck(marked.text == "$quote He paused.")
                sceneCheck(marked.spanStyles.any { it.start == 0 && it.end == quote.length && it.item.background.alpha > 0f })
            } else {
                onNode(cited).assertDoesNotExist()
                visible("This passage has changed since it was saved, so it isn’t highlighted.")
            }
            onNode(hasTextL(quote) and !cited).assertIsDisplayed()
            sceneCheck(server.log.none { it.endsWith("/intelligence/run") || it.endsWith("/ask") })
        }
        if (shot.key in setOf("saved-study", "saved-passage")) {
            val original = shot.key == "saved-passage"
            val title = hasTextL(if (original) "Why does Paul trust Duncan without testing him?"
                else "The sound tells Paul someone has entered.")
            val heading = androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
            onAllNodes(title and heading).onFirst().assertIsDisplayed()
            onAllNodes(hasTextL("On this passage")).onFirst().assertExists()
            onAllNodes(hasTextL(if (original) "Saved explanation" else "Question") and
                androidx.compose.ui.test.hasClickAction()).onFirst().assertExists()
            if (model.isTv) onAllNodes(title and androidx.compose.ui.test.isFocused()).onFirst().assertIsDisplayed()
            onAllNodes(hasTextL("Read passage")).onFirst().assertExists()
            sceneCheck(server.log.none { it.endsWith("/intelligence/run") || it.endsWith("/ask") })
        }
        if (shot.key == "explain-saved") {
            visible("Saved to Notes")
            sceneCheck(server.log.count { it.endsWith("intelligence/save") } == 1)
            sceneCheck(server.log.count { it.endsWith("intelligence/run") } == 1)
        }
        if (shot.key.startsWith("cards-")) {
            val label = when (shot.key) {
                "cards-home" -> "1 card due"
                "cards-prompt" -> "Reveal answer"
                "cards-answer" -> "Got it  ·  3 days"
                "cards-done" -> "Done"
                else -> "Review due flashcards"
            }
            visible(label)
            if (shot.key == "cards-done") {
                sceneCheck(server.log.count { it.endsWith("notebook/review") } == 1)
                visible("One card reviewed. Your next review is scheduled.")
            }
            if (shot.key == "cards-prompt") {
                sceneCheck(server.log.none { it.endsWith("/intelligence/run") })
                onAllNodes(hasTextL("He hears the door open behind him.")).onFirst().assertDoesNotExist()
            }
            if (model.isTv && shot.key !in setOf("cards-due", "cards-home"))
                onAllNodes(hasTextL(label)).onFirst().assertIsFocused()
        }
        if (shot.key in setOf("explain-preparing", "quiz-preparing", "recap-preparing")) {
            val stop = onAllNodes(hasTextL("Stop")).onFirst().assertIsDisplayed()
            if (model.isTv) stop.assertIsFocused()
        }
        if (shot.key == "recap-stopped") {
            onAllNodes(hasTextL("From your reading")).onFirst().assertIsDisplayed()
            sceneCheck(server.log.any { it.endsWith("/cancel") })
        }
        if (shot.key == "recap-blocked") onAllNodes(hasTextL("Use passages")).onFirst().assertIsDisplayed()
        if (shot.key in setOf("explain-unchecked", "recap-unchecked", "quiz-unchecked", "study-malformed", "explain-unchecked-passages",
                "explain-unchecked-large", "quiz-unchecked-large")) {
            fun shown(text: String) = onAllNodes(hasTextL(text, substring = true)).fetchSemanticsNodes().isNotEmpty()
            for (hidden in listOf(UNCHECKED_TEXT, UNCHECKED_LINK, UNCHECKED_ANSWER)) sceneCheck(!shown(hidden)) { "$name shows text that failed the quality bar" }
            // One generated request, never retried. Only the reader's own choice asks for passages.
            sceneCheck(server.log.count { it.endsWith("/intelligence/run") } == if (shot.key == "explain-unchecked-passages") 2 else 1) { "$name: ${server.log}" }
            if (shot.key == "study-malformed") {
                sceneCheck(shown("didn’t pass WordPerch’s checks")) { "$name has no explanation" }
                val action = onAllNodes(hasTextL("Use passages")).onFirst().assertIsDisplayed()
                if (model.isTv) action.assertIsFocused()
            } else if (shot.key == "explain-unchecked-passages") {
                sceneCheck(!shown("Showing the original passages") && shown("Source passage")) { "$name did not recover" }
            } else {
                sceneCheck(shown("Showing the original passages")) { "$name has no fallback" }
                val action = onAllNodes(hasTextL(if (shot.key.startsWith("quiz-")) "Quiz from passages" else "Use passages")).onFirst()
                action.assertIsDisplayed()
                if (model.isTv) action.assertIsFocused()
                onAllNodes(hasContentDescriptionL("Read passage in chapter 7")).onFirst().assertExists()
            }
        }
        when (shot.key) {
            "note-conflict" -> {
                visible("Keep mine")
                visible("Keep synced")
                visible("Decide later")
            }
            "note-later" -> visible("Compare note edits")
            "study-home", "study-home-large" -> {
                for (label in listOf("Resume quiz", "1 card due", "Saved explanation", "Saved recap")) {
                    val node = onAllNodes(hasTextL(label, substring = true)).onFirst()
                    node.assertExists()
                    if (!model.isTv) {
                        val item = node.fetchSemanticsNode()
                        val x = item.positionInRoot.x
                        sceneCheck(x >= 0 && x + item.size.width <= onRoot().fetchSemanticsNode().boundsInRoot.right) {
                            "$label would need a horizontal swipe"
                        }
                        if (item.boundsInRoot.height == 0f) node.performScrollTo()
                        node.assertIsDisplayed()
                    }
                }
            }
            "account-leave", "account-leave-large" -> {
                visible("Before you sign out")
                visible("Sign out of WordPerch")
                visible("Cancel")
                onAllNodes(hasTextL("Series")).onFirst().assertDoesNotExist()
                onAllNodes(hasTextL("Sign out")).onFirst().assertDoesNotExist()
                onAllNodes(hasTextL("ChatGPT · Account 2")).onFirst().assertExists()
                if (shot.key == "account-leave-large") sceneCheck(model.reduceMotion)
                onAllNodes(hasTextL("Finish sign-out")).onFirst().assertExists()
                onAllNodes(hasTextL("Review keys")).onFirst().assertExists()
            }
            "account-leave-detail" -> {
                visible("Sign out and revoke")
                for (label in listOf("Preferred model", "Continue with ChatGPT", "Account 2 · Switch or add"))
                    onAllNodes(hasTextL(label)).onFirst().assertDoesNotExist()
            }
            "account-leave-key" -> {
                visible("Manage keys")
                onAllNodes(hasTextL("Dismiss warning")).onFirst().assertExists()
                onAllNodes(hasTextL("Connect OpenRouter")).onFirst().assertDoesNotExist()
            }
            "account-leave-back" -> {
                visible("No remaining connections or reminders on this device.")
                visible("Sign out of WordPerch")
            }
            "account-leave-cancel" -> {
                visible("Sign out")
                onAllNodes(hasTextL("Before you sign out")).onFirst().assertDoesNotExist()
            }
            "account-leave-delete", "account-empty" -> visible("Delete your profile?")
            "account-leave-server" -> visible("Change server?")
            "account-expired" -> {
                onAllNodes(hasTextL("Account 2 · Switch or add")).onFirst().assertExists()
                onAllNodes(hasTextL("Sign out and revoke")).onFirst().assertExists()
                onAllNodes(hasTextL("Continue with ChatGPT")).onFirst().assertDoesNotExist()
            }
            "account-switch-large" -> {
                sceneCheck(model.reduceMotion)
                val warning = onAllNodes(hasTextL("Review access")).onFirst()
                warning.performScrollTo().assertIsDisplayed()
                sceneCheck(warning.fetchSemanticsNode().config[SemanticsProperties.Selected])
                for (number in listOf(1, 3)) {
                    val choice = onAllNodes(hasTextL("Account $number")).onFirst()
                    sceneCheck(!choice.fetchSemanticsNode().config[SemanticsProperties.Selected])
                }
            }
            "account-switch" -> {
                onAllNodes(hasTextL("Continue with ChatGPT")).onFirst().assertExists()
                onAllNodes(hasTextL("Sign out and revoke")).onFirst().assertDoesNotExist()
            }
            "account-uncertain" -> {
                onAllNodes(hasTextL("How to disconnect")).onFirst().assertExists()
                onAllNodes(hasTextL("Dismiss warning")).onFirst().assertExists()
                onAllNodes(hasTextL("Manage usage")).onFirst().assertDoesNotExist()
                onAllNodes(hasTextL("Continue with ChatGPT")).onFirst().assertDoesNotExist()
            }
            "account-closing" -> {
                visible("Sign out and revoke")
                onAllNodes(hasTextL("Dismiss warning")).onFirst().assertDoesNotExist()
                onAllNodes(hasTextL("Continue with ChatGPT")).onFirst().assertDoesNotExist()
            }
            "account-models", "account-model-missing" -> {
                val last = if (shot.key == "account-models") "Cedar" else "Clear preference"
                onAllNodes(hasTextL(last)).onFirst().performScrollTo().assertIsDisplayed()
                onAllNodes(hasTextL("Birch")).onFirst().assertIsDisplayed()
            }
            "account-model-limit" -> visible("Preferred model")
            "account-model-saved" -> {
                visible("Birch")
                onAllNodes(hasTextL("Clear preference")).onFirst().assertExists()
                onAllNodes(hasTextL("Cedar")).onFirst().assertDoesNotExist()
            }
            "account-review" -> {
                // Device routes sit in the one account list, marked as this device's (#27).
                val keys = onAllNodes(hasTextL("On this device · Review keys")).onFirst()
                keys.performScrollTo()
                keys.assertIsDisplayed()
                visible("On this device · Review access")
            }
            "account-dismiss" -> {
                onAllNodes(hasTextL("Account 2 · Switch or add")).onFirst().assertExists()
                onAllNodes(hasTextL("Continue with ChatGPT")).onFirst().assertExists()
                onAllNodes(hasTextL("Dismiss warning")).onFirst().assertDoesNotExist()
                onAllNodes(hasTextL("Signed out. ChatGPT confirmed revocation of this session.")).onFirst().assertDoesNotExist()
            }
            "account-limits" -> onAllNodes(hasTextL("Input only")).onFirst().assertExists()
            // A long shelf (#77): scrolled far down, the grid has loaded the pages ahead by itself, each book once.
            "library-long" -> {
                val grid = onNode(androidx.compose.ui.test.hasScrollToIndexAction())
                repeat(6) { step ->
                    grid.performScrollToIndex(30 * (step + 1))
                    repeat(4) { Thread.sleep(30); mainClock.advanceTimeBy(200); waitForIdle() }
                }
                // Each page holds 30 books, so reaching the 181st means the grid fetched five more pages without a tap.
                val target = "Lantern of Sable Island 2"
                onAllNodes(hasTextL(target, substring = true) or hasContentDescriptionL(target, substring = true))
                    .onFirst().assertExists()
            }
            // The library is down (#93): Home says so. On a TV the remote can reach the banner, but the book keeps first focus.
            "offline-library-down" -> {
                val banner = onAllNodes(hasTextL("Library offline. Opened books still read.")).onFirst().fetchSemanticsNode()
                if (model.isTv) {
                    sceneCheck(SemanticsProperties.Focused in banner.config) { "The TV's library-offline banner can't be reached with the remote" }
                    sceneCheck(!banner.config[SemanticsProperties.Focused]) { "The TV's library-offline banner took the first focus" }
                    onNode(androidx.compose.ui.test.isFocused() and hasTextL("Continue reading")).assertExists()
                }
            }
            "account-chatgpt" -> onAllNodes(hasTextL("Continue with ChatGPT")).onFirst().assertExists()
            "account-signed-in", "account-identity" -> onAllNodes(hasTextL("Sign out and revoke")).onFirst().assertExists()
            "account-revoked" -> onAllNodes(hasTextL("Signed out. ChatGPT confirmed revocation of this session.")).onFirst().assertExists()
            "account-removed", "account-key-review" -> {
                val message = if (shot.key == "account-removed") "Key removed from this device" else "We couldn’t verify the key"
                onAllNodes(hasTextL(message, substring = true)).onFirst().assertExists()
                onAllNodes(hasTextL("Manage keys")).onFirst().assertExists()
                onAllNodes(hasTextL("Dismiss warning")).onFirst().assertExists()
                onAllNodes(hasTextL("Connect OpenRouter")).onFirst().assertDoesNotExist()
            }
            "connector" -> visible("Check both screens")
            "plan-ready" -> visible("Model")
            "plan-choices" -> visible("Sample B")
            "plan-pending" -> visible("Approve on your computer")
            "plan-answer" -> visible("Mara left the key in Jory’s care by the river.")
            "usage-warning" -> {
                if (model.isTv) {
                    // A paired TV is a shared screen: no personal totals, even if a server sent some.
                    sceneCheck(onAllNodes(hasTextL("Last 24 hours")).fetchSemanticsNodes().isEmpty())
                } else {
                    shown("You’ve used 16 of 20 AI requests for the last 24 hours.")
                    shown("16 of 20")
                    shown("About $0.03")
                }
                sceneCheck(server.log.none { it.endsWith("/intelligence/run") || it.endsWith("/ask") })
            }
            "usage-stopped" -> {
                shown("You’ve used today’s 20 AI requests. More open up as earlier ones pass 24 hours. Your books, notes and sources still work.")
                shown("20 of 20")
            }
            "usage-activity" -> {
                // The unconfirmed request was marked; it offers Undo and sent nothing to a model.
                shown("Undo")
                shown("Sample Router 3")
                sceneCheck(onAllNodes(hasTextL("Mark as not charged")).fetchSemanticsNodes().isEmpty())
                sceneCheck(server.log.any { it.contains("/intelligence/usage/u-lost") })
                sceneCheck(server.log.none { it.endsWith("/intelligence/run") || it.endsWith("/ask") })
            }
            "usage-about" -> {
                visible("About this answer")
                shown("We couldn’t confirm whether this was charged.")
                shown("1,210 in")
                shown("Cost unknown")
                shown("Check again")
            }
            "plugins-registry" -> {
                shown("Community plugins")
                shown("Send requests to dictionary.example.test (new in this version)")
                shown("Allow and update")
                shown("Allow and install")
                shown("Not signed by a key you trust for this registry.")
            }
            "plugins-reader" -> {
                shown("Plugins your server allows")
                shown("Reading streaks")
                shown("Word lookup")
            }
            "usage-admin" -> {
                shown("AI request limits")
                shown("Each day")
                shown("asked about, and which books, stays private to them.")
            }
            "activity" -> {
                visible("Manage usage")
                visible("Explain")
                sceneCheck(server.log.none { it.endsWith("/intelligence/run") || it.endsWith("/ask") })
                val list = androidx.compose.ui.test.hasScrollAction() and androidx.compose.ui.test.hasAnyDescendant(
                    hasTextL("Manage usage"))
                val bounds = onAllNodes(list).onFirst().fetchSemanticsNode().boundsInRoot
                val taskbar = if (minOf(size.width, size.height) >= 600) 40 else 0
                sceneCheck(bounds.bottom <= size.height - safeArea(size).getBottom(Density(1f)) - taskbar) {
                    "Activity scrolls behind the system controls in $name"
                }
            }
            "model-advice", "model-quality" -> {
                val name = if (shot.key == "model-advice") "Sample A" else "Sample B"
                visible("Use $name")
                sceneCheck(server.savedModelSettings.tasks.isEmpty())
                sceneCheck(server.log.none { it.endsWith("/intelligence/run") || it.endsWith("/ask") })
            }
            "model-pin" -> {
                visible("Sample B")
                sceneCheck(server.savedModelSettings.tasks == mapOf("explain" to "local:gemma"))
                sceneCheck(server.savedModelSettings.defaultModel == "auto")
                sceneCheck(server.log.none { it.endsWith("/intelligence/run") || it.endsWith("/ask") })
            }
            "model-next-ask" -> {
                visible("Sample B")
                sceneCheck(server.log.count { it.endsWith("/ask") } == 1)
                sceneCheck(server.savedModelSettings.tasks.isEmpty() && server.savedModelSettings.defaultModel == "auto")
            }
            "model-missing" -> {
                visible("Model unavailable")
                val item = onAllNodes(hasTextL("Unavailable favorite 1")).onFirst()
                item.performScrollTo()
                mainClock.advanceTimeBy(500)
                item.assertIsDisplayed()
            }
            "model-override" -> {
                visible("Gemma 3")
                sceneCheck(server.log.count { it.endsWith("me/intelligence") } >= 3)
            }
            "ask-return" -> {
                visible("Minimize")
                runOnUiThread { model.back() }
                mainClock.advanceTimeBy(800)
                waitForIdle()
                visible("Contents")
                visible("More")
                onAllNodes(hasContentDescriptionL("Play")).onFirst().assertDoesNotExist()
            }
            "book-confirm", "book-report" -> {
                visible("Cancel")
                visible(if (shot.key == "book-confirm") "Start over" else "Send")
                onAllNodes(hasTextL("Library")).onFirst().assertDoesNotExist()
            }
            "passage-note" -> if (!model.isTv) {
                visible("Cancel")
                visible("Save note")
            }
            "page-menu", "page-menu-layout" -> if (device == "phone") {
                visible("Close Display")
                visible(if (shot.key == "page-menu") "Text size" else "Line spacing")
            }
        }
        // The remote's focus sits on the control named [label], or on the row that shows it.
        fun focusedOn(label: String) {
            val text = hasTextL(label, substring = true) or
                hasContentDescriptionL(label, substring = true)
            onNode(androidx.compose.ui.test.isFocused() and (text or androidx.compose.ui.test.hasAnyDescendant(text)))
                .assertExists("$name: the remote's focus should be on $label")
        }
        fun remote(key: Key) {
            onRoot().performKeyInput { pressKey(key) }
            repeat(8) {
                androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                mainClock.advanceTimeBy(100)
                waitForIdle()
                Thread.sleep(30)
            }
        }
        val keyboard = device == "tablet" || device == "web"
        // A remote walk at large text outlasts a scene's time limit; tablet and web walk the large scenes by Tab,
        // and a TV renders them without a walk.
        studyTraversal[shot.key]?.takeIf { model.isTv && shot.key !in largeTextPreviews || keyboard }?.let { required ->
            if (shot.key in largeTextPreviews) check(model.reduceMotion) { "$name: large text runs with Reduce Motion" }
            fun focusedNode() = onAllNodes(androidx.compose.ui.test.isFocused()).fetchSemanticsNodes().firstOrNull()
            fun said(n: androidx.compose.ui.semantics.SemanticsNode): String = (n.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() +
                n.config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text }).joinToString(" ").ifBlank { n.children.joinToString(" ") { said(it) } }.trim()
            fun whole(n: androidx.compose.ui.semantics.SemanticsNode) = androidx.compose.ui.geometry.Rect(n.positionInRoot, n.size.toSize())
            // Controls by what a screen reader says: a lazy list rebuilds a control it scrolled away, with a new id.
            val seen = linkedSetOf<String>()
            fun settle(ms: Long) {
                androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                mainClock.advanceTimeBy(ms)
                waitForIdle()
            }
            // A lighter settle than [remote]: a focus move takes a frame or two, and every TV frame is costly to draw.
            // Only a control still scrolling into view gets more time, in [note].
            fun step(key: Key) {
                onRoot().performKeyInput { pressKey(key) }
                settle(32)
            }
            fun inView(n: androidx.compose.ui.semantics.SemanticsNode) = n.boundsInRoot.let { b ->
                b.height >= minOf(n.size.height.toFloat(), size.height * 0.9f) - 1 && b.width >= n.size.width - 1
            }
            fun note(how: String): androidx.compose.ui.semantics.SemanticsNode? {
                var n = focusedNode() ?: return null
                val label = said(n)
                check(label.isNotBlank()) { "$name: a control reached $how has nothing for a screen reader to say" }
                if (seen.add(label)) {
                    repeat(4) {
                        if (inView(n)) return@repeat
                        settle(160)
                        n = focusedNode() ?: return null
                    }
                    check(inView(n)) { "$name: \"$label\" took the focus without coming into view (${n.boundsInRoot} of ${n.size})" }
                }
                return n
            }
            if (model.isTv) {
                // From the first focus, every direction from every control in the result, as far as it leads. The
                // result's area is where its own controls lie, scrolled or not; the TV's tabs and anything else
                // outside it is named but not followed, as moving there could leave the result.
                val start = note("first") ?: error("$name: nothing has the remote's focus")
                val marks = required.flatMap { want ->
                    onAllNodes(androidx.compose.ui.test.hasText(want, substring = true) or
                        androidx.compose.ui.test.hasContentDescription(want, substring = true)).fetchSemanticsNodes()
                }.plus(start).associate { said(it) to whole(it) }
                val first = marks.values.reduce { a, b -> androidx.compose.ui.geometry.Rect(minOf(a.left, b.left), minOf(a.top, b.top),
                    maxOf(a.right, b.right), maxOf(a.bottom, b.bottom)) }.inflate(24f)
                fun controls() = onAllNodes(androidx.compose.ui.test.SemanticsMatcher("focusable") { SemanticsActions.RequestFocus in it.config })
                    .fetchSemanticsNodes().map { said(it) to whole(it) }
                // Where the area is now: it scrolls with the result, measured by a control of the result still composed.
                fun area(now: List<Pair<String, androidx.compose.ui.geometry.Rect>> = controls()): androidx.compose.ui.geometry.Rect {
                    val (label, at) = now.firstOrNull { it.first in marks } ?: return first
                    val was = marks.getValue(label)
                    return first.translate(at.left - was.left, at.top - was.top)
                }
                fun named(label: String) = androidx.compose.ui.test.SemanticsMatcher("says \"$label\"") {
                    SemanticsActions.RequestFocus in it.config && said(it) == label
                }
                // Back to a control the walk found: still composed, or scrolled back into a lazy list.
                fun reach(label: String): Boolean {
                    if (focusedNode()?.let(::said) == label) return true
                    if (onAllNodes(named(label)).fetchSemanticsNodes().isEmpty()) {
                        for (list in onAllNodes(androidx.compose.ui.test.hasScrollToIndexAction()).fetchSemanticsNodes()) {
                            runCatching { onNode(androidx.compose.ui.test.SemanticsMatcher("list ${list.id}") { it.id == list.id }).performScrollToNode(named(label)) }
                            if (onAllNodes(named(label)).fetchSemanticsNodes().isNotEmpty()) break
                        }
                    }
                    if (onAllNodes(named(label)).fetchSemanticsNodes().isEmpty()) return false
                    onAllNodes(named(label)).onFirst().performSemanticsAction(SemanticsActions.RequestFocus)
                    settle(32)
                    return focusedNode()?.let(::said) == label
                }
                if (System.getenv("WP_WALK_DEBUG") != null) {
                    println("walk $name area ${area()}")
                    onAllNodes(androidx.compose.ui.test.hasClickAction()).fetchSemanticsNodes().forEach {
                        println("walk $name control \"${said(it)}\" ${whole(it)} focus=${SemanticsActions.RequestFocus in it.config}")
                    }
                }
                val queue = ArrayDeque(listOf(said(start)))
                val expanded = mutableSetOf<String>()
                fun done() = required.all { want -> seen.any { it.contains(want) } }
                // Stops once every required control is reached: a full walk of a TV result outlasts a scene's time limit.
                while (queue.isNotEmpty() && expanded.size < 36 && !done()) {
                    val label = queue.removeFirst()
                    if (!expanded.add(label)) continue
                    for (key in listOf(Key.DirectionDown, Key.DirectionRight, Key.DirectionLeft, Key.DirectionUp)) {
                        if (done()) break
                        if (!reach(label)) {
                            if (System.getenv("WP_WALK_DEBUG") != null) println("walk $name: can't return to \"$label\"; focus on \"${focusedNode()?.let(::said)}\", ${onAllNodes(named(label)).fetchSemanticsNodes().size} found")
                            break
                        }
                        // Only toward another control of the result. Beyond its edge lie the TV's tabs and, beside
                        // Notes, the list whose focus picks another note, so a step there would leave the result.
                        val here = whole(focusedNode() ?: break)
                        val all = controls()
                        val now = area(all)
                        val others = all.map { it.second }.filter { it != here && now.contains(it.center) }
                        val ahead = when (key) {
                            Key.DirectionDown -> others.any { it.top >= here.bottom - 1 }
                            Key.DirectionUp -> others.any { it.bottom <= here.top + 1 }
                            Key.DirectionRight -> others.any { it.left >= here.right - 1 }
                            else -> others.any { it.right <= here.left + 1 }
                        }
                        if (!ahead) {
                            if (System.getenv("WP_WALK_DEBUG") != null) println("walk $name: nothing $key of \"$label\" at $here")
                            continue
                        }
                        step(key)
                        val next = note("with $key from \"$label\"") ?: continue
                        if (System.getenv("WP_WALK_DEBUG") != null) println("walk $name: \"$label\" $key -> \"${said(next)}\" at ${whole(next)}")
                        if (said(next) !in expanded && area().contains(whole(next).center)) queue.add(said(next))
                    }
                }
            } else repeat(48) {
                step(Key.Tab)
                note("by Tab")
            }
            println("walked $name by ${if (model.isTv) "remote" else "Tab"}: ${seen.size} controls, ${seen.joinToString(" | ")}")
            val missing = required.filter { want -> seen.none { it.contains(want) } }
            check(missing.isEmpty()) {
                "$name: the ${if (model.isTv) "remote" else "keyboard"} never reaches $missing; it reached $seen"
            }
        }
        if (shot.key.startsWith("inbox-")) {
            sceneCheck(model.tvInbox) { "$name should show the Inbox panel" }
            focusedOn(if (shot.key == "inbox-failed") "Try again" else "Close")
            if (shot.key == "inbox-empty") visible("Nothing new")
        }
        if (shot.key.startsWith("talk-")) talkScene(shot.key, name, model, server)
        if (shot.key.startsWith("recap-setup")) recapSetupScene(shot.key, name, model, server)
        if (shot.key.startsWith("note-proposal")) proposalScene(shot.key, name, model, server)
        if (shot.key.startsWith("tab-")) tabScene(shot.key, name, model)
        // The progress popover goes on its own after 3 s (#73), so the scene opens it just before the capture.
        if (shot.key == "reader-progress") {
            onAllNodes(androidx.compose.ui.test.hasContentDescription("Reading position")).onFirst().performClick()
            repeat(4) {
                androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
                mainClock.advanceTimeBy(100)
                waitForIdle()
            }
            val shown = onAllNodes(androidx.compose.ui.test.hasTestTag("reader-progress")).fetchSemanticsNodes()
            check(shown.isNotEmpty()) { "$name: a tap on the line should show the chapter's and the book's progress" }
            val said = shown.flatMap { it.config.getOrNull(androidx.compose.ui.semantics.SemanticsProperties.Text).orEmpty().map { t -> t.text } }
            check(said.any { it.startsWith("Chapter ") } && said.any { it.startsWith("Book ") }) { "$name: the popover should name the chapter and the book, said $said" }
        }
        if (System.getenv("WP_PARITY_TREE") != null) println(onRoot(useUnmergedTree = true).printToString(6))
        val image = onRoot().captureToImage().toAwtImage()
        ImageIO.write(image, "png", File(out, "$name.png"))
        val texts = ArrayList<kotlinx.serialization.json.JsonObject>()
        collectTexts(onRoot(useUnmergedTree = true).fetchSemanticsNode(), texts)
        File(out, "$name.json").writeText(JsonArray(texts).toString())
        File(out, "$name.overflow.json").writeText(JsonArray(cut.sorted().map { kotlinx.serialization.json.JsonPrimitive(it) }).toString())
        val review = audit(onRoot().fetchSemanticsNode(), device)
        File(out, "$name.audit.json").writeText(review.toString())
        // #31: on Intelligence screens every control is labeled and, off TV, at least 48 by 48 dp.
        if (intelligenceScene.containsMatchIn(shot.key)) {
            val problems = listOfNotNull(
                review["unlabeled"]!!.jsonArray.takeIf { it.isNotEmpty() }?.let { "$name has unlabeled controls: $it" },
                review["small"]!!.jsonArray.takeIf { it.isNotEmpty() }?.let { "$name has controls under 48 dp: $it" })
            // WP_AUDIT_SOFT lists every problem in one run instead of stopping at the first.
            if (System.getenv("WP_AUDIT_SOFT") != null) problems.forEach { println("AUDIT $it") }
            else sceneCheck(problems.isEmpty()) { problems.joinToString("; ") }
        }
        if (shot.key == "inbox-failed") {
            // The network returns: Try again loads the list and the remote moves to its first item.
            server.inboxDown = false
            remote(Key.Enter)
            focusedOn("A new book is ready")
            remote(Key.Escape)
            sceneCheck(!model.tvInbox) { "Back should close the Inbox panel" }
            focusedOn("Inbox")
        }
        if (shot.key == "inbox-loading") {
            remote(Key.Enter)
            sceneCheck(!model.tvInbox) { "Close should close the Inbox panel" }
            focusedOn("Inbox")
        }
        if (device == "tv" && shot.key in setOf("home", "search")) {
            // The remote's path around the featured book: Up from a card to the right of its buttons
            // comes back to them, and the tab bar sits above them. Search has no featured book.
            fun focused() = onNode(androidx.compose.ui.test.isFocused()).fetchSemanticsNode()
            fun label(node: androidx.compose.ui.semantics.SemanticsNode): String = (node.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() +
                node.config.getOrNull(SemanticsProperties.Text).orEmpty()).joinToString(" ").ifBlank { node.children.joinToString(" ") { child -> label(child) } }
            if (shot.key == "home") {
                // The tab bar above the featured book is checked on the Android TV emulator (tests/integration/tv_home_focus.py).
                val hero = focused()
                val start = label(hero)
                remote(Key.DirectionDown)
                sceneCheck(focused().id != hero.id) { "$name: Down should leave the featured book's buttons" }
                remote(Key.DirectionRight)
                remote(Key.DirectionRight)
                val card = label(focused())
                remote(Key.DirectionUp)
                sceneCheck(focused().id == hero.id) { "$name: Up from \"$card\" should return to \"$start\", not \"${label(focused())}\"" }
                // From deep in the rows, coming back up shows the whole featured book again, not just its buttons
                // under the tab bar (#120, seen on a BRAVIA with several rows).
                fun top(id: Int): Float {
                    fun find(node: androidx.compose.ui.semantics.SemanticsNode): androidx.compose.ui.semantics.SemanticsNode? =
                        if (node.id == id) node else node.children.firstNotNullOfOrNull { find(it) }
                    return find(onRoot(useUnmergedTree = true).fetchSemanticsNode())!!.boundsInRoot.top
                }
                val home = top(hero.id)
                repeat(3) { remote(Key.DirectionDown) }
                sceneCheck(top(hero.id) < home - 100f) { "$name: Down through the rows should scroll Home (button at ${top(hero.id)}, started at $home)" }
                var ups = 0
                while (focused().id != hero.id && ups++ < 6) remote(Key.DirectionUp)
                sceneCheck(focused().id == hero.id) { "$name: Up from deep in the rows should reach \"$start\", not \"${label(focused())}\"" }
                sceneCheck(kotlin.math.abs(top(hero.id) - home) < 1f) {
                    "$name: back on \"$start\", Home should scroll to the top (button at ${top(hero.id)}, at the top it is at $home)"
                }
            } else {
                // Search results have no featured book above them: Up from the first result reaches the search field.
                visible("andy")
                remote(Key.DirectionDown)
                val result = focused()
                remote(Key.DirectionUp)
                sceneCheck(focused().id != result.id) { "$name: Up from the first result should leave the results" }
            }
        }
        if (device == "phone" && shot.key == "note-edit" && size.width < size.height) {
            val top = safeArea(size).getTop(Density(1f))
            val back = visible("Back").fetchSemanticsNode().boundsInRoot
            sceneCheck(back.top >= top) { "$name draws the editor's Back under the status bar (top ${back.top}, inset $top)" }
        }
        if (device == "phone" && shot.key == "saved-study" && size.width < size.height) {
            // An open note's tint runs up under the status bar (#118). A frame that pads the note below the
            // inset leaves a flat band whose colour jumps at the inset line; the note's gradient changes smoothly.
            val top = safeArea(size).getTop(Density(1f))
            fun channels(rgb: Int) = listOf(rgb shr 16 and 255, rgb shr 8 and 255, rgb and 255)
            for (x in listOf(4, size.width / 2, size.width - 5)) {
                val above = channels(image.getRGB(x, top - 2))
                val below = channels(image.getRGB(x, top + 2))
                sceneCheck(above.zip(below).all { (a, b) -> kotlin.math.abs(a - b) <= 3 }) {
                    "$name leaves a band under the status bar at x=$x: $above above the inset, $below below"
                }
            }
            val back = visible("Back to notes").fetchSemanticsNode().boundsInRoot
            sceneCheck(back.top >= top) { "$name draws Back to notes under the status bar (top ${back.top}, inset $top)" }
        }
        if (device == "phone" && (shot.key.startsWith("word-") || shot.key.startsWith("xray-") ||
                shot.key in setOf("passage-note", "book-confirm", "book-report", "account-signed-in"))) {
            if (shot.key == "account-signed-in") visible("Got it")
            val safe = safeArea(size)
            val bottom = safe.getBottom(Density(1f))
            val side = safe.getLeft(Density(1f), androidx.compose.ui.unit.LayoutDirection.Ltr)
            // Compare the safe strip with the padding just inside the sheet. A background
            // on the reader alone passes a bounds test but leaves a visible band here.
            fun checkEdges(frame: java.awt.image.BufferedImage) {
                val floor = frame.height - bottom
                val surface = frame.getRGB(frame.width / 2, floor - 5)
                for (y in floor until frame.height) for (x in 0 until frame.width) {
                    sceneCheck(frame.getRGB(x, y) == surface) { "$name has an uncovered bottom at $x, $y" }
                }
                for (x in 0 until side) {
                    sceneCheck(frame.getRGB(x, floor - 32) == surface && frame.getRGB(frame.width - x - 1, floor - 32) == surface) {
                        "$name has an uncovered landscape edge at $x"
                    }
                }
            }
            checkEdges(image)
            if (shot.key.startsWith("word-")) {
                for (label in listOf("Ask", "Save word", "Highlight")) {
                    val bounds = visible(label).fetchSemanticsNode().boundsInRoot
                    sceneCheck(bounds.bottom <= size.height - bottom && bounds.left >= side && bounds.right <= size.width - side) {
                        "$label crosses the safe area in $name"
                    }
                }
                val handle = visible("lantern").fetchSemanticsNode().boundsInRoot.center
                fun pull(distance: Float) {
                    onRoot().performTouchInput { swipe(handle, handle + androidx.compose.ui.geometry.Offset(0f, distance), 320) }
                    mainClock.advanceTimeBy(600)
                    waitForIdle()
                }
                pull(32f)
                visible("Save word")
                checkEdges(onRoot().captureToImage().toAwtImage())
                pull(180f)
                sceneCheck(onAllNodes(hasTextL("Save word")).fetchSemanticsNodes().isEmpty())
                sceneCheck(model.route is Route.Reader) { "Dismissing $name should stay on the page" }
            }
        }
        if (device == "phone" && shot.key in setOf("page-display", "page-contents", "page-menu", "page-menu-layout")) {
            val panel = if (shot.key == "page-contents") "Contents" else "Display"
            fun shown(label: String) = onAllNodes(hasContentDescriptionL(label) or hasTextL(label))
                .fetchSemanticsNodes().isNotEmpty()
            sceneCheck(shown("Close $panel") && !shown("More")) { "$panel must isolate the reader controls" }
            // Tap where the reader mode switch would be. The same point is outside a landscape panel.
            if (shot.key.startsWith("page-menu")) {
                onAllNodes(hasTextL(panel)).onFirst().performTouchInput {
                    swipe(center, center + androidx.compose.ui.geometry.Offset(0f, 210f), 290)
                }
            } else onRoot().performTouchInput { click(androidx.compose.ui.geometry.Offset(width * 0.32f, height * 0.11f)) }
            mainClock.advanceTimeBy(500)
            waitForIdle()
            sceneCheck(!shown("Close $panel") && shown("Contents") && shown("More")) {
                "Dismissal should close only $panel and return to Page"
            }
        }
        // One dismissal and safe-area standard for every sheet (#74). Back (Escape calls the same model.back()),
        // a tap on the scrim and a downward swipe each take one step: a page inside a sheet, or an unsaved
        // draft's question, before the sheet itself. A phone sheet's surface reaches every edge.
        if (!model.isTv && (shot.key in setOf("xray-entry", "book-report", "account-leave-detail", "passage-note", "listen-sleep"))) {
            fun shown(label: String) = onAllNodes(hasContentDescriptionL(label) or hasTextL(label))
                .fetchSemanticsNodes().any { it.boundsInRoot.width > 0 }
            fun settle() { repeat(3) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(300); waitForIdle() } }
            fun back() { runOnUiThread { model.back() }; settle() }
            val roomy = size.height > 600
            // The titles each page of the sheet can show; the topmost one on screen marks the sheet's top.
            val headings = when (shot.key) {
                "xray-entry" -> listOf("Mara", "X-Ray"); "book-report" -> listOf("Report a problem")
                "account-leave-detail" -> listOf("ChatGPT · Account 2", "Before you sign out")
                "passage-note" -> listOf("Highlight"); else -> listOf("Sleep timer")
            }
            // Tap the scrim: beside a centred or side sheet, above a phone's. Without room above (a landscape
            // phone, a tall sheet), take the same step with Back.
            fun dismissOnce() {
                val point = if (device != "phone") androidx.compose.ui.geometry.Offset(size.width * 0.06f, size.height * 0.5f) else {
                    val inset = safeArea(size).getTop(Density(1f)).toFloat()
                    val top = headings.flatMap { onAllNodes(hasTextL(it)).fetchSemanticsNodes() }
                        .filter { it.boundsInRoot.width > 0 }.minOfOrNull { it.boundsInRoot.top } ?: inset
                    androidx.compose.ui.geometry.Offset(size.width * 0.5f, (inset + top - 48f) / 2).takeIf { top - 48f > inset + 12f }
                }
                if (point == null) back() else { onRoot().performTouchInput { click(point) }; settle() }
            }
            when (shot.key) {
                "xray-entry" -> {
                    sceneCheck(shown("Back to X-Ray")) { "$name should open on Mara's page" }
                    dismissOnce()
                    sceneCheck(!shown("Back to X-Ray") && shown("This chapter")) { "$name: one step from a person's page should return to the X-Ray list" }
                    back()
                    sceneCheck(!shown("This chapter") && model.route is Route.Reader) { "$name: a second Back should close X-Ray and stay on the page" }
                }
                "book-report" -> {
                    onAllNodes(androidx.compose.ui.test.hasSetTextAction()).onFirst()
                        .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.SetText) { it(androidx.compose.ui.text.AnnotatedString("The cover is wrong")) }
                    settle()
                    dismissOnce()
                    sceneCheck(shown("Discard your report?") && shown("Send")) { "$name: a written report should ask before it is lost" }
                    back()
                    sceneCheck(!shown("Discard your report?") && shown("Send")) { "$name: Back on the question should keep writing" }
                    back()
                    onAllNodes(hasTextL("Discard")).onFirst().performClick()
                    settle()
                    sceneCheck(!shown("Send") && !shown("What's wrong?") && model.bookMenu != null) { "$name: Discard should return to the book menu" }
                    dismissOnce()
                    sceneCheck(model.bookMenu == null && model.route is Route.Book) { "$name: one more step should close the menu and stay on the book" }
                }
                "account-leave-detail" -> {
                    sceneCheck(shown("Back to accounts")) { "$name should open on an account" }
                    if (device == "phone" && roomy) {
                        // Swipe the sheet down by its title, the topmost text on it.
                        val title = onAllNodes(hasTextL("ChatGPT · Account 2")).fetchSemanticsNodes()
                            .minBy { it.boundsInRoot.top }.boundsInRoot.center
                        onRoot().performTouchInput { swipe(title, title + androidx.compose.ui.geometry.Offset(0f, 220f), 320) }
                        settle()
                    } else dismissOnce()
                    sceneCheck(!shown("Back to accounts") && shown("Before you sign out")) { "$name: one step from an account should return to the list of accounts" }
                    dismissOnce()
                    sceneCheck(!shown("Before you sign out")) { "$name: one more step should close the review" }
                }
                "passage-note" -> {
                    dismissOnce()
                    sceneCheck(shown("Discard your changes?") && shown("Save note")) { "$name: a written note should ask before it is lost" }
                    onAllNodes(hasTextL("Discard")).onFirst().performClick()
                    settle()
                    sceneCheck(!shown("Save note") && model.route is Route.Reader) { "$name: Discard should close the note and stay on the page" }
                }
                "listen-sleep" -> {
                    sceneCheck(shown("End of chapter")) { "$name should show the sleep timer" }
                    if (device == "phone") {
                        val safe = safeArea(size)
                        val bottom = safe.getBottom(Density(1f))
                        val side = safe.getLeft(Density(1f), androidx.compose.ui.unit.LayoutDirection.Ltr)
                        val floor = image.height - bottom
                        val surface = image.getRGB(image.width / 2, floor - 3)
                        for (y in floor until image.height) for (x in side until image.width - side) {
                            sceneCheck(image.getRGB(x, y) == surface) { "$name leaves the bottom edge uncovered at $x, $y" }
                        }
                        for (x in 0 until side) sceneCheck(image.getRGB(x, floor - 3) == surface && image.getRGB(image.width - x - 1, floor - 3) == surface) {
                            "$name leaves a landscape edge uncovered at $x"
                        }
                        val done = onAllNodes(hasTextL("Done")).onFirst().fetchSemanticsNode().boundsInRoot
                        sceneCheck(done.bottom <= size.height - bottom && done.left >= side && done.right <= size.width - side) { "$name: Done crosses the safe area at $done" }
                    }
                    dismissOnce()
                    sceneCheck(!shown("End of chapter") && shown("Play")) { "$name: one step should close the timer and stay in Listen" }
                }
            }
        }
        // #185: the last sheets on the standard. Each check fails on the code before it.
        if (shot.key in setOf("book-more", "settings-pick", "note-save", "note-conflict-under", "oidc-admin-invite", "oidc-admin-permissions")) {
            fun shown(label: String) = onAllNodes(hasContentDescriptionL(label) or hasTextL(label))
                .fetchSemanticsNodes().any { it.boundsInRoot.width > 0 }
            fun settle() { repeat(3) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(300); waitForIdle() } }
            fun back() { runOnUiThread { model.back() }; settle() }
            when (shot.key) {
                // On a remote, closing a sheet puts focus back on the control that opened it.
                "book-more" -> {
                    onAllNodes(hasTextL("More")).onFirst().performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.RequestFocus)
                    settle()
                    focusedOn("More")
                    remote(Key.Enter)
                    sceneCheck(model.bookMenu != null) { "$name: More should open the book menu" }
                    remote(Key.Escape)
                    sceneCheck(model.bookMenu == null && model.route is Route.Book) { "$name: Back should close the menu and stay on the book" }
                    focusedOn("More")
                }
                // A sheet's scrim covers the screen, so the navigation drawn above it is gone while it is open.
                "settings-pick" -> if (device != "phone") {
                    sceneCheck(shown("Open on")) { "$name should show the choice" }
                    val tabs = onAllNodes(androidx.compose.ui.test.SemanticsMatcher.expectValue(
                        androidx.compose.ui.semantics.SemanticsProperties.Role, androidx.compose.ui.semantics.Role.Tab))
                        .fetchSemanticsNodes().filter { it.boundsInRoot.width > 0 }
                    sceneCheck(tabs.isEmpty()) { "$name: the navigation stays above the scrim (${tabs.size} tabs)" }
                    back()
                    sceneCheck(model.route == Route.Home("settings") && onAllNodes(androidx.compose.ui.test.SemanticsMatcher.expectValue(
                        androidx.compose.ui.semantics.SemanticsProperties.Role, androidx.compose.ui.semantics.Role.Tab))
                        .fetchSemanticsNodes().any { it.boundsInRoot.width > 0 }) { "$name: closing the choice should bring the navigation back" }
                }
                // Back while a spoken note is on its way lets it arrive, then closes. It never cancels it.
                "note-save" -> {
                    val gate = kotlinx.coroutines.CompletableDeferred<Unit>()
                    server.draftGate = gate
                    focusedOn("Finish on my phone")
                    remote(Key.Enter)
                    sceneCheck(shown("Sending to your server.")) { "$name: the note should be on its way" }
                    // Every button is off while it is sent; the status line keeps the focus, so keys still arrive (#190).
                    focusedOn("Sending to your server.")
                    remote(Key.Escape)
                    sceneCheck(shown("Closes once your server has it.")) { "$name: Escape while sending should reach Back" }
                    fun open() = onAllNodes(hasTextL("Note on this passage", substring = true))
                        .fetchSemanticsNodes().any { it.boundsInRoot.width > 0 }
                    sceneCheck(open()) { "$name: Back while sending should keep the note" }
                    sceneCheck(server.sentDrafts.isEmpty())
                    gate.complete(Unit)
                    repeat(40) { if (server.sentDrafts.isEmpty() || open()) { Thread.sleep(50); settle() } }
                    sceneCheck(server.sentDrafts.size == 1) { "$name: the note should still reach the phone" }
                    sceneCheck(!open()) { "$name: the panel should close once the note is sent" }
                }
                // A layer beneath the comparison (a note's unsaved changes) waits: Back decides later first.
                "note-conflict-under" -> {
                    visible("Keep mine")
                    back()
                    sceneCheck(model.notice != "under") { "$name: Back reached the layer beneath the comparison" }
                    sceneCheck(!shown("Keep mine") && model.route is Route.Reader) { "$name: Back should close the comparison" }
                }
                // On a phone the invite sheet swipes down like every other sheet.
                "oidc-admin-invite" -> {
                    sceneCheck(shown("Invite a reader")) { "$name should show the invite sheet" }
                    if (device == "phone") {
                        // The sheet reaches the bottom edge and a landscape phone's sides, as every phone sheet does (#190).
                        val safe = safeArea(size)
                        val bottom = safe.getBottom(Density(1f))
                        val side = safe.getLeft(Density(1f), androidx.compose.ui.unit.LayoutDirection.Ltr)
                        val floor = image.height - bottom
                        val surface = image.getRGB(image.width / 2, floor - 3)
                        for (y in floor until image.height) for (x in side until image.width - side) {
                            sceneCheck(image.getRGB(x, y) == surface) { "$name leaves the bottom edge uncovered at $x, $y" }
                        }
                        for (x in 0 until side) sceneCheck(image.getRGB(x, floor - 3) == surface && image.getRGB(image.width - x - 1, floor - 3) == surface) {
                            "$name leaves a landscape edge uncovered at $x"
                        }
                        val create = onAllNodes(hasTextL("Create invite")).onFirst().fetchSemanticsNode().boundsInRoot
                        sceneCheck(create.bottom <= size.height - bottom && create.right <= size.width - side) { "$name: Create invite crosses the safe area at $create" }
                        val title = onAllNodes(hasTextL("Invite a reader")).fetchSemanticsNodes()
                            .filter { it.boundsInRoot.width > 0 }.maxBy { it.boundsInRoot.top }.boundsInRoot
                        onRoot().performTouchInput {
                            down(title.center); repeat(12) { moveBy(androidx.compose.ui.geometry.Offset(0f, 30f)) }; up()
                        }
                    } else back()
                    settle()
                    sceneCheck(!shown("Kavita username")) { "$name: one step should close the invite sheet" }
                }
                // Changed permissions ask before they are lost.
                "oidc-admin-permissions" -> {
                    fun loaded() = onAllNodes(hasTextL("Download books")).fetchSemanticsNodes().isNotEmpty()
                    // A landscape phone has the reader's Permissions below the fold, where the scene's tap missed it.
                    if (!loaded() && !shown("Discard your changes?")) {
                        onAllNodes(hasTextL("Permissions")).onFirst().performScrollTo().performClick()
                        settle()
                    }
                    repeat(20) { if (!loaded()) settle() }
                    onAllNodes(hasTextL("Download books")).onFirst().performScrollTo().performClick()
                    settle()
                    back()
                    sceneCheck(shown("Discard your changes?") && shown("Save")) { "$name: changed permissions should ask before they are lost" }
                    onAllNodes(hasTextL("Discard")).onFirst().performClick()
                    settle()
                    sceneCheck(!shown("Download books")) { "$name: Discard should close the permissions" }
                }
            }
        }
        // #138: what each new sign-in scene must show.
        if (shot.key in setOf("oidc-admin-sign-in", "oidc-sign-in-provider-only", "oidc-pair-scanned")) {
            fun present(label: String) = onAllNodes(hasTextL(label, substring = true) or hasContentDescriptionL(label))
                .fetchSemanticsNodes().isNotEmpty()
            repeat(10) { if (!present(when (shot.key) { "oidc-admin-sign-in" -> "Permissions by group"; "oidc-pair-scanned" -> "Living room TV"; else -> "Continue with" })) {
                androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(300); waitForIdle() } }
            when (shot.key) {
                "oidc-admin-sign-in" -> sceneCheck(present("Identity provider") && present("Redirect URI") && present("Permissions by group") && present("friends")) {
                    "$name: the owner's sign-in page should show the provider, its redirect URI and the group permissions" }
                "oidc-sign-in-provider-only" -> sceneCheck(present("Continue with Household ID") && !present("Your Kavita password")) {
                    "$name: with password sign-in off, only the provider's button shows" }
                "oidc-pair-scanned" -> sceneCheck(present("Pair “Living room TV”?")) { "$name: a scanned TV code should be looked up for approval" }
            }
        }
        // #99: Home's curated rows, shown under their own titles, as shelves or focusable rails, and turned off in Settings.
        // Lending (#100).
        if (shot.key in setOf("book-borrowed", "book-borrowed-menu", "book-lend", "admin-lending")) {
            fun present(label: String) = onAllNodes(hasTextL(label) or hasContentDescriptionL(label))
                .fetchSemanticsNodes().isNotEmpty()
            fun settle() { repeat(6) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(250); waitForIdle() } }
            fun press(label: String) {
                onAllNodes(hasTextL(label) or hasContentDescriptionL(label)).onFirst().performClick()
                settle()
            }
            settle()
            when (shot.key) {
                "book-borrowed" -> {
                    sceneCheck(present("Borrowed from Sam until Jan 13")) { "$name: a borrowed book should say whose it is and until when" }
                    sceneCheck(!present("Download original") && !present("Keep on this device")) { "$name: a borrowed book offers no download" }
                }
                "book-borrowed-menu" -> {
                    sceneCheck(present("Sam lent you this book until Jan 13, 2027. Your place, notes and highlights stay yours after you give it back.")) {
                        "$name: the loan page should say whose it is and what stays"
                    }
                    press("Renew for 21 more days")
                    sceneCheck(present("Renewed until Feb 3, 2027.") && present("You've renewed it once already.")) { "$name: a loan renews once" }
                    sceneCheck(present("Give it back to Sam")) { "$name: the borrower can give it back" }
                    ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-renewed.png"))
                }
                "book-lend" -> {
                    sceneCheck(present("Lend to Sam") && present("Lend to Robin")) { "$name: the lender should see whom they can lend it to" }
                    press("Lend to Sam")
                    sceneCheck(present("Ask Sam for it back, due Jan 13, 2027") && !present("Lend to Sam")) { "$name: the lender should see who has it" }
                    ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-lent.png"))
                    press("Ask Sam for it back, due Jan 13, 2027")
                    sceneCheck(present("Asked Sam for it back.") && present("Lend to Sam")) { "$name: the lender can recall it" }
                }
                "admin-lending" -> {
                    sceneCheck(present("Readers can lend books")) { "$name: Settings should show the lending switch" }
                    val switch = onAllNodes(hasTextL("Readers can lend books")).onFirst()
                    runCatching { switch.performScrollTo() }; settle()
                    switch.performClick(); settle()
                    val lendingRow = hasTextL("Readers can lend books") or androidx.compose.ui.test.hasAnyDescendant(hasTextL("Readers can lend books"))
                    sceneCheck(onAllNodes(androidx.compose.ui.test.SemanticsMatcher.expectValue(androidx.compose.ui.semantics.SemanticsProperties.StateDescription, "Off") and lendingRow)
                        .fetchSemanticsNodes().isNotEmpty()) { "$name: the owner can turn lending off" }
                    ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-off.png"))
                }
            }
        }
        if (shot.key in setOf("home-no-library", "sign-in-invite-expired", "sign-in-invite-other", "pair-new-code")) {
            fun present(label: String) = onAllNodes(androidx.compose.ui.test.hasText(label, substring = true) or androidx.compose.ui.test.hasContentDescription(label))
                .fetchSemanticsNodes().isNotEmpty()
            fun settle() { repeat(8) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(250); waitForIdle() } }
            fun press(label: String) {
                val node = onAllNodes((androidx.compose.ui.test.hasText(label) and androidx.compose.ui.test.hasClickAction()) or
                    (androidx.compose.ui.test.hasClickAction() and androidx.compose.ui.test.hasAnyDescendant(androidx.compose.ui.test.hasText(label)))).onFirst()
                runCatching { node.performScrollTo() }
                node.performSemanticsAction(SemanticsActions.OnClick)
                settle()
            }
            settle()
            when (shot.key) {
                "home-no-library" -> check(present("No library shared with") && present("can't see any library") && present("Check again") &&
                    !present("No books yet")) { "$name: a reader whose account sees no library is told so, not that it's empty" }
                "sign-in-invite-expired", "sign-in-invite-other" -> {
                    press("I have an invitation code")
                    // Username, password and the invitation from the link the owner sent.
                    for ((i, text) in listOf("sam", "synthetic-password", "Q7".repeat(21) + "x").withIndex())
                        onAllNodes(androidx.compose.ui.test.hasSetTextAction())[i]
                            .performSemanticsAction(SemanticsActions.SetText) { it(androidx.compose.ui.text.AnnotatedString(text)) }
                    settle()
                    press("Sign in")
                    if (shot.key == "sign-in-invite-expired") check(present("This invitation expired") && present("ask the owner for a new one")) {
                        "$name: an expired invitation says so, with what to do"
                    } else check(present("for a different Kavita account") && present("the account the owner invited")) {
                        "$name: an invitation for someone else says so, with what to do"
                    }
                    ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-refused.png"))
                }
                "pair-new-code" -> {
                    check(present("Scan to sign in") && present("Q5P7 SQT3")) { "$name: the TV shows its code" }
                    press("New code")
                    check(server.pairingsCancelled >= 1) { "$name: a new code drops the old one" }
                }
            }
        }
        if (shot.key.startsWith("setup-") || shot.key in setOf("admin-setup", "finish-on-web")) {
            fun present(label: String) = onAllNodes(hasTextL(label, substring = true) or hasContentDescriptionL(label))
                .fetchSemanticsNodes().isNotEmpty()
            fun settle() { repeat(8) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(250); waitForIdle() } }
            // Every tap and every field a person fills, from an empty server to the reader (#76).
            var taps = 0
            fun press(label: String) {
                val node = onAllNodes((hasTextL(label) and androidx.compose.ui.test.hasClickAction()) or
                    (androidx.compose.ui.test.hasClickAction() and androidx.compose.ui.test.hasAnyDescendant(hasTextL(label)))).onFirst()
                runCatching { node.performScrollTo() }
                node.performSemanticsAction(SemanticsActions.OnClick); taps++
                settle()
            }
            fun fill(index: Int, text: String) {
                onAllNodes(androidx.compose.ui.test.hasSetTextAction())[index]
                    .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.SetText) { it(androidx.compose.ui.text.AnnotatedString(text)) }
                taps++
                settle()
            }
            fun shoot(suffix: String) = ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-$suffix.png"))
            settle()
            when (shot.key) {
                "setup-welcome" -> {
                    sceneCheck(present("Welcome to WordPerch") && present("Open your first book")) { "$name: an empty server opens on a welcome" }
                    press("Get started")
                    sceneCheck(present("Become the owner") && present("wordperch admin claim")) { "$name: the first step makes the owner, with the host's code" }
                    shoot("owner")
                }
                "setup-library" -> {
                    sceneCheck(present("Connect your library") && present("Skip for now")) { "$name: Library can be skipped" }
                    fill(0, "http://kavita:5000"); fill(1, "wrong-key-0001")
                    press("Verify and connect")
                    sceneCheck(present("Kavita didn't accept that Auth Key")) { "$name: a wrong key says so and what to do" }
                    sceneCheck(present("http://kavita:5000")) { "$name: the address stays after an error" }
                    sceneCheck(!present("wrong-key-0001")) { "$name: the key is never shown" }
                    shoot("wrong-key")
                    fill(1, "nothing-key-0001")
                    press("Verify and connect")
                    sceneCheck(present("Nothing answered at that address")) { "$name: an address with nothing there says so" }
                    shoot("unreachable")
                }
                "setup-preview" -> {
                    sceneCheck(present("Here's your library") && present("in Fiction and Family shelf")) { "$name: the preview names what Kavita showed" }
                    press("Continue")
                    sceneCheck(present("Invite your household")) { "$name: Continue moves on to Invite" }
                }
                "setup-preview-empty" -> sceneCheck(present("Your library looks empty") && present("Check again") && present("give your account access")) {
                    "$name: an empty library says what to try in Kavita"
                }
                "setup-invite" -> {
                    fill(0, "sam")
                    press("Make an invitation")
                    sceneCheck(present("Send sam this link") && present("?invite=")) { "$name: an invitation has a link, a code and a QR code" }
                    sceneCheck(onAllNodes(hasContentDescriptionL("A code that opens sam's invitation")).fetchSemanticsNodes().isNotEmpty()) { "$name: the QR code shows" }
                    shoot("made")
                }
                "setup-read" -> sceneCheck(present("Open your first book") && present("Sign in to read")) { "$name: Read signs the owner in" }
                "setup-ready" -> {
                    sceneCheck(present("You're nearly set up") && present("Do it now")) { "$name: a skipped step can be taken up again" }
                    press("Do it now")
                    sceneCheck(present("Invite your household")) { "$name: Do it now goes back to the skipped step" }
                }
                "admin-setup" -> {
                    sceneCheck(present("Finish setting up") && present("3 of 5 steps done") && present("Invite, Read")) { "$name: Admin says what's left of setup" }
                    shoot("card")
                    press("Continue setup")
                    sceneCheck(present("Invite your household")) { "$name: the card goes back to the first step left" }
                }
                "finish-on-web" -> {
                    sceneCheck(present("Finish setting up on the web") && present("https://books.example.com/reader/#/setup")) { "$name: a device sends the owner to the web setup" }
                    sceneCheck(onAllNodes(hasContentDescriptionL("A code that opens this server's setup in a browser")).fetchSemanticsNodes().isNotEmpty()) { "$name: with a QR code" }
                }
                "setup-walk" -> {
                    press("Get started")
                    fill(0, "Robin"); fill(1, "A".repeat(43)); press("Become the owner")
                    sceneCheck(present("Connect your library")) { "$name: claiming leads to Library" }
                    fill(0, "http://kavita:5000"); fill(1, "owner-key-0001"); press("Verify and connect")
                    sceneCheck(present("Here's your library")) { "$name: connecting leads to Preview" }
                    press("Continue")
                    fill(0, "sam"); press("Make an invitation"); press("Continue")
                    sceneCheck(present("Open your first book") && present("Start reading")) { "$name: the owner reads with the key they connected with" }
                    press("Start reading")
                    // A book from the library the owner hasn't started.
                    val title = "Leviathan Wakes"
                    val cover = onAllNodes((hasContentDescriptionL(title, substring = true) and androidx.compose.ui.test.hasClickAction()) or
                        (hasTextL(title) and androidx.compose.ui.test.hasClickAction())).onFirst()
                    runCatching { cover.performScrollTo() }
                    cover.performSemanticsAction(SemanticsActions.OnClick); taps++; settle()
                    val read = listOf("Start", "Resume", "Start reading", "Continue reading").first { onAllNodes(hasTextL(it)).fetchSemanticsNodes().isNotEmpty() }
                    press(read)
                    repeat(6) { settle() }
                    sceneCheck(model.stack.lastOrNull() is wordperch.ui.screens.Route.Reader) { "$name: the walk should end in the reader, at ${model.stack.lastOrNull()}" }
                    println("setup-walk: $name took $taps taps and fields from an empty server to a book open in the reader")
                    sceneCheck(taps < 15) { "$name: $taps taps, more than 15" }
                    shoot("reader")
                }
            }
        }
        if (shot.key == "home-borrowed") {
            fun present(label: String) = onAllNodes(hasTextL(label) or hasContentDescriptionL(label))
                .fetchSemanticsNodes().isNotEmpty()
            sceneCheck(present("Borrowed")) { "$name: Home should show the Borrowed row" }
            // Scrolling to the why line leaves it at the bottom; a drag up brings the row's books into view.
            runCatching { onAllNodes(hasTextL("From Sam until Jan 13")).onFirst().performScrollTo() }
            runCatching { onRoot().performTouchInput { swipe(center, center.copy(y = center.y - height / 3f), 400) } }
            repeat(4) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(250); waitForIdle() }
            sceneCheck(present("From Sam until Jan 13")) { "$name: the Borrowed row says whose books they are and until when" }
            sceneCheck(present("Dune")) { "$name: the Borrowed row holds the lent book" }
            ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-row.png"))
        }
        if (shot.key.startsWith("home-curated")) {
            fun present(label: String) = onAllNodes(hasTextL(label) or hasContentDescriptionL(label))
                .fetchSemanticsNodes().isNotEmpty()
            fun settle() { repeat(4) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(250); waitForIdle() } }
            fun reach(label: String) {
                sceneCheck(present(label)) { "$name: Home should show $label" }
                runCatching { onAllNodes(hasTextL(label)).onFirst().performScrollTo() }
                settle()
            }
            when (shot.key) {
                "home-curated" -> {
                    reach("Next in your series")
                    sceneCheck(present("Leviathan Wakes") && present("Children of Ruin")) { "$name: the series row should hold its books" }
                    sceneCheck(present("What comes next in series you're reading")) { "$name: each row says why it's there" }
                    reach("Holiday reads")
                    sceneCheck(present("Christmas is on December 25")) { "$name: the themed row says why it's there" }
                    // A leading themed row comes right after Continue reading, before the reader's other rows.
                    fun top(label: String) = onAllNodes(hasTextL(label)).onFirst().fetchSemanticsNode().positionInRoot.y
                    sceneCheck(top("Holiday reads") < top("Next in your series")) { "$name: the leading row should come before Next in your series" }
                    reach("Back on your shelf")
                    sceneCheck(!present("Also reading")) { "$name: books back on the shelf leave Also reading" }
                    ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-rows.png"))
                    // On TV the row is a rail: the remote moves along it.
                    if (model.isTv) {
                        // Recently added holds the book too; the curated rail comes after it.
                        onAllNodes(hasContentDescriptionL("Leviathan Wakes")).let { it[it.fetchSemanticsNodes().size - 1] }
                            .performSemanticsAction(androidx.compose.ui.semantics.SemanticsActions.RequestFocus)
                        settle()
                        fun onCover(title: String) = onNode(androidx.compose.ui.test.isFocused() and hasContentDescriptionL(title))
                            .assertExists("$name: the remote's focus should be on $title")
                        onCover("Leviathan Wakes")
                        remote(Key.DirectionRight)
                        onCover("Children of Ruin")
                    }
                }
                "home-curated-off" -> {
                    reach("Next in your series")
                    sceneCheck(!present("Holiday reads")) { "$name: a row turned off in Settings stays off Home" }
                }
                "home-curated-settings" -> for (label in listOf("Next in your series", "Unread from authors you finish", "Short reads for tonight", "Back on your shelf", "Because you read", "Seasonal and themed")) {
                    sceneCheck(present(label)) { "$name: Settings should list the $label row" }
                }
            }
        }
        // #99: the owner's Home controls: tomorrow's preview, a theme turned off, one pinned, and the layout frozen.
        if (shot.key == "admin-home") {
            fun present(label: String) = onAllNodes(hasTextL(label) or hasContentDescriptionL(label))
                .fetchSemanticsNodes().isNotEmpty()
            fun settle() { repeat(6) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(250); waitForIdle() } }
            fun press(label: String) {
                val node = onAllNodes(hasContentDescriptionL(label)).onFirst()
                runCatching { node.performScrollTo() }
                node.performClick()
                settle()
            }
            settle()
            for (label in listOf("Write row titles with your server's model", "Freeze today's layout", "Preview", "Holidays and seasons", "Your dates"))
                sceneCheck(present(label)) { "$name: the Home page should show $label" }
            sceneCheck(present("Holiday reads") && present("Leads Home")) { "$name: tomorrow's preview should show the holiday row leading" }
            sceneCheck(present("It's winter")) { "$name: tomorrow's preview should show the winter row" }
            press("Show For winter evenings")
            sceneCheck(!present("It's winter")) { "$name: a theme turned off should leave the preview" }
            press("Pin Back to school")
            sceneCheck(present("Pinned") && present("Pinned by your server's owner")) { "$name: a pinned theme should show, marked pinned" }
            press("Freeze today's layout")
            fun shows(part: String) = onAllNodes(hasTextL(part, substring = true)).fetchSemanticsNodes().isNotEmpty()
            sceneCheck(shows("· Frozen") && shows("Home keeps the themed rows of")) { "$name: freezing should keep today's rows" }
            ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-changed.png"))
        }
        // #102: a swipe from the leading edge goes back one step, the same step as Back. Fails on the code before it.
        if (shot.key in setOf("swipe-book", "swipe-reader", "swipe-settings")) {
            fun settle() { repeat(4) { androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications(); mainClock.advanceTimeBy(250); waitForIdle() } }
            val y = 0.55f
            // A finger from [from] to [to] (shares of the width) over [steps] moves of [every] ms; lifted unless [hold].
            fun drag(from: Float, to: Float, steps: Int, every: Long, hold: Boolean = false, rise: Float = 0f) {
                onRoot().performTouchInput {
                    val start = androidx.compose.ui.geometry.Offset(width * from, height * y)
                    down(start)
                    for (i in 1..steps) moveTo(start + androidx.compose.ui.geometry.Offset(width * (to - from) * i / steps, -height * rise * i / steps), delayMillis = every)
                    if (!hold) up()
                }
                settle()
            }
            fun lift() { onRoot().performTouchInput { up() }; settle() }
            val edge = 4f / size.width
            when (shot.key) {
                "swipe-book" -> {
                    sceneCheck(model.route is Route.Book && model.stack.size > 1) { "$name: the scene starts on a book over Home" }
                    // Held a quarter of the way, the book follows the finger and Home shows beneath.
                    drag(edge, 0.25f, 20, 32, hold = true)
                    sceneCheck(swiping(model)) { "$name: a drag from the leading edge should uncover the screen beneath" }
                    ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$name-held.png"))
                    lift()
                    sceneCheck(model.route is Route.Book) { "$name: letting go short of a third should stay on the book" }
                    // A slow drag past a third goes back.
                    drag(edge, 0.6f, 30, 32)
                    sceneCheck(model.route == Route.Home()) { "$name: a drag past a third should go back to Home, was ${model.route}" }
                    // A quick flick from the edge goes back from a short distance.
                    runOnUiThread { model.open(Route.Book("75", "")) }; settle()
                    drag(edge, 0.16f, 3, 16)
                    sceneCheck(model.route == Route.Home()) { "$name: a flick should go back, was ${model.route}" }
                    // A drag that starts away from the edge, or runs up the screen, belongs to the page.
                    runOnUiThread { model.open(Route.Book("75", "")) }; settle()
                    drag(0.4f, 0.95f, 30, 32)
                    sceneCheck(model.route is Route.Book) { "$name: a drag from mid-screen should not go back" }
                    drag(edge, 0.1f, 20, 32, rise = 0.3f)
                    sceneCheck(model.route is Route.Book) { "$name: an upward scroll from the edge should not go back" }
                }
                // In the reader a swipe turns the page; only the back button goes back.
                "swipe-reader" -> {
                    sceneCheck(model.route is Route.Reader) { "$name: the scene starts in the reader" }
                    drag(edge, 0.7f, 30, 32)
                    sceneCheck(model.route is Route.Reader) { "$name: a swipe in the reader should never go back, was ${model.route}" }
                }
                // On a phone a section page is a step of its own: the swipe returns to the list first.
                "swipe-settings" -> {
                    if (sectionPage(model)) {
                        sceneCheck(model.settingsSection != null) { "$name: the scene starts on a section page" }
                        drag(edge, 0.6f, 30, 32)
                        sceneCheck(model.settingsSection == null && model.route == Route.Home("settings")) { "$name: the swipe should return to the sections, was ${model.route} ${model.settingsSection}" }
                    }
                    drag(edge, 0.6f, 30, 32)
                    sceneCheck(model.route == Route.Home()) { "$name: from Settings the swipe goes back to Home, was ${model.route}" }
                }
            }
        }
        // A paused player keeps every essential action on screen, apart from the others, and only its own. Page,
        // Focus and Listen share one bar (#73): Back, the modes and More above; Play where it applies, and Display.
        if (shot.key in setOf("focus-paused", "listen", "focus-large", "listen-large", "reader-controls")) {
            val screen = androidx.compose.ui.geometry.Rect(0f, 0f, size.width.toFloat(), size.height.toFloat())
            val insets = safeArea(size)
            val inside = androidx.compose.ui.geometry.Rect(
                insets.getLeft(Density(1f), androidx.compose.ui.unit.LayoutDirection.Ltr).toFloat(), insets.getTop(Density(1f)).toFloat(),
                size.width - insets.getRight(Density(1f), androidx.compose.ui.unit.LayoutDirection.Ltr).toFloat(), size.height - insets.getBottom(Density(1f)).toFloat())
            fun node(label: String) = (onAllNodes(hasContentDescriptionL(label, substring = false)).fetchSemanticsNodes() +
                onAllNodes(hasTextL(label, substring = false)).fetchSemanticsNodes()).firstOrNull()
            val page = shot.key == "reader-controls"
            val essentials = listOfNotNull(if (model.isTv) null else "Back", if (page) null else "Play", "Focus", "Listen", "Page", "More", "Display")
            for (label in essentials) {
                val b = checkNotNull(node(label)) { "$name has no $label" }.boundsInRoot
                sceneCheck(b.width > 0 && b.left >= inside.left - 0.5f && b.top >= inside.top - 0.5f && b.right <= inside.right + 0.5f && b.bottom <= inside.bottom + 0.5f) {
                    "$name: $label at $b is outside the safe area $inside"
                }
                if (!model.isTv && label !in setOf("Focus", "Listen", "Page")) sceneCheck(b.width >= 44f * density.density - 1 && b.height >= 44f * density.density - 1) {
                    "$name: $label at $b is smaller than 44 × 44"
                }
            }
            sceneCheck(node("Settings") == null) { "$name: the player's options are under More and Display, not Settings" }
            if (!page) for (label in listOf("Search in book", "Bookmark this page", "Remove bookmark", "About ")) {
                sceneCheck(onAllNodes(hasContentDescriptionL(label, substring = true)).fetchSemanticsNodes().none { it.boundsInRoot.overlaps(screen) }) {
                    "$name still offers the hidden page's $label"
                }
            }
            val taps = onAllNodes(androidx.compose.ui.test.hasClickAction()).fetchSemanticsNodes()
                .filter { it.boundsInRoot.width > 0 && it.boundsInRoot.overlaps(screen) }
            fun label(n: androidx.compose.ui.semantics.SemanticsNode) = (n.config.getOrNull(androidx.compose.ui.semantics.SemanticsProperties.ContentDescription)
                ?: n.config.getOrNull(androidx.compose.ui.semantics.SemanticsProperties.Text)?.map { it.text })?.joinToString() ?: "#${n.id}"
            for ((i, a) in taps.withIndex()) for (b in taps.drop(i + 1)) {
                val o = a.boundsInRoot.intersect(b.boundsInRoot)
                val nested = generateSequence(a.parent) { it.parent }.any { it.id == b.id } || generateSequence(b.parent) { it.parent }.any { it.id == a.id }
                sceneCheck(nested || o.width <= 1f || o.height <= 1f) { "$name: ${label(a)} and ${label(b)} overlap at $o" }
            }
        }
        // At 320 dp and 1.3× or 2× text, every text on the player bar and in its progress popover keeps to one whole
        // line inside the screen. Off, the bar spells out no progress; on, only the chapter's, never the book's (#73).
        if (fit) {
            val player = androidx.compose.ui.test.hasTestTag("reader-player")
            check(onAllNodes(player, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()) { "$name: the player bar isn't showing" }
            val texts = onAllNodes(androidx.compose.ui.test.hasAnyAncestor(player) and
                androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult), useUnmergedTree = true).fetchSemanticsNodes()
            check(texts.isNotEmpty()) { "$name: no text on the player bar" }
            val popover = androidx.compose.ui.test.hasTestTag("reader-progress")
            val inPopover = onAllNodes(androidx.compose.ui.test.hasAnyAncestor(popover), useUnmergedTree = true).fetchSemanticsNodes().map { it.id }.toSet()
            val said = mutableListOf<String>()
            for (n in texts) {
                val layouts = mutableListOf<TextLayoutResult>()
                n.config[SemanticsActions.GetTextLayoutResult].action?.invoke(layouts)
                val layout = layouts.firstOrNull() ?: continue
                val text = layout.layoutInput.text.text
                if (text.isBlank()) continue
                if (n.id !in inPopover) said += text
                check(layout.lineCount == 1 && !layout.hasVisualOverflow) { "$name: \"$text\" wraps or is cut short (${layout.lineCount} lines)" }
                val b = n.boundsInRoot
                check(b.width >= n.size.width - 1 && b.left >= -0.5f && b.right <= size.width + 0.5f && b.top >= -0.5f && b.bottom <= size.height + 0.5f) {
                    "$name: \"$text\" at $b is clipped or off the screen"
                }
            }
            val figures = said.filter { '%' in it }
            check(figures.none { it.startsWith("Book") }) { "$name: the bar shows the book's progress: $figures" }
            if (name.endsWith("-label")) check(figures.size == 1) { "$name: the bar should show the chapter's progress once, showed $figures" }
            else check(figures.isEmpty()) { "$name: with the setting off the bar is the line alone, but it shows $figures" }
        }
        // The remote maps the same actions in every mode (#73): Down brings the bar, and the bar takes no Back.
        if (model.isTv && shot.key in setOf("reader", "focus")) {
            onRoot().performKeyInput { pressKey(Key.DirectionDown) }
            mainClock.advanceTimeBy(600)
            waitForIdle()
            sceneCheck(onAllNodes(hasContentDescriptionL("Display") or hasTextL("Display"))
                .fetchSemanticsNodes().isNotEmpty()) { "$name: Down should bring the bar" }
            check(onAllNodes(androidx.compose.ui.test.hasText("%", substring = true)).fetchSemanticsNodes().none {
                it.config.getOrNull(androidx.compose.ui.semantics.SemanticsProperties.Text).orEmpty().any { t -> t.text.startsWith("Book ") }
            }) { "$name: the bar should leave the book's progress to the popover and Contents" }
            // To the line from where focus starts (Page's actions are below it, Focus's Play above) shows the popover.
            val (to, from) = if (shot.key == "reader") Key.DirectionUp to Key.DirectionDown else Key.DirectionDown to Key.DirectionUp
            onRoot().performKeyInput { pressKey(to) }
            repeat(4) { mainClock.advanceTimeBy(100); waitForIdle() }
            check(onAllNodes(androidx.compose.ui.test.hasTestTag("reader-progress")).fetchSemanticsNodes().isNotEmpty()) {
                "$name: moving to the line should show the chapter's and the book's progress"
            }
            onRoot().performKeyInput { pressKey(from) }
            repeat(4) { mainClock.advanceTimeBy(100); waitForIdle() }
        }
        if (shot.key in setOf("focus", "focus-paused", "listen", "reader", "reader-controls")) {
            runOnUiThread {
                sceneCheck(model.back() && model.route is wordperch.ui.screens.Route.Home) {
                    "One Back should leave the reader, from any mode and with its bar showing. Landed on ${model.route}"
                }
            }
        }
        println("rendered $name (${texts.size} texts) route=${model.route} starting=${model.starting} requests=${server.log}")
    }
}

private val measurer by lazy {
    androidx.compose.ui.text.TextMeasurer(
        androidx.compose.ui.text.font.createFontFamilyResolver(), Density(1f), androidx.compose.ui.unit.LayoutDirection.Ltr,
    )
}

/** Half the space a set line height adds around the font's own line, in pixels. */
private fun halfLeading(layout: TextLayoutResult): Float {
    val style = layout.layoutInput.style
    if (!style.lineHeight.isSpecified) return 0f
    val set = layout.getLineBottom(0) - layout.getLineTop(0)
    val natural = measurer.measure("Hg", style.copy(lineHeight = androidx.compose.ui.unit.TextUnit.Unspecified, lineHeightStyle = null),
        density = layout.layoutInput.density).size.height.toFloat()
    // Negative when the set height is tighter than the font: the browser's glyph box then overflows the line.
    return (set - natural) / 2
}

/** Every visible text with its tight bounds and style, the same fields the prototype's HTML gives. */
/**
 * What #31's accessibility audit reads from a screen: every control a finger or pointer can use, with its label and
 * touch area; what a screen reader announces on its own (live regions); whether Stop or Cancel can be reached; and,
 * on TV, which control has focus. Renders are at density 1, so sizes are in dp.
 */
/** The Intelligence screens #31 audits: Explain, Ask, Word, X-Ray, Recap, Quiz, saved study, answers and the model sheets. */
private val intelligenceScene = Regex("^(usage-|explain|ask|word|xray|recap|quiz|saved|study|cards-answer|plan-|model-|account-model|intelligence|highlight-|compare-|chapter-recap|talk-answering|cited-)")

internal fun audit(root: SemanticsNode, device: String): kotlinx.serialization.json.JsonObject {
    fun label(n: SemanticsNode): String = (n.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() +
        n.config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } +
        listOfNotNull(n.config.getOrNull(SemanticsProperties.EditableText)?.text)).joinToString(" ").trim()
    val controls = ArrayList<kotlinx.serialization.json.JsonObject>()
    val live = ArrayList<String>()
    var focused: String? = null
    fun walk(n: SemanticsNode) {
        val c = n.config
        val visible = n.boundsInRoot.width > 0 && n.boundsInRoot.height > 0
        // A control scrolled partly out of view is measured whole: its laid-out size, or its touch area if larger.
        val clipped = n.boundsInRoot.height < n.size.height - 1 || n.boundsInRoot.width < n.size.width - 1
        if (visible && (SemanticsActions.OnClick in c || SemanticsActions.SetText in c) && !c.contains(SemanticsProperties.Disabled)) {
            val touch = n.touchBoundsInRoot
            controls += kotlinx.serialization.json.buildJsonObject {
                put("label", kotlinx.serialization.json.JsonPrimitive(label(n)))
                put("width", kotlinx.serialization.json.JsonPrimitive(if (clipped) maxOf(n.size.width, touch.width.toInt()) else touch.width.toInt()))
                put("height", kotlinx.serialization.json.JsonPrimitive(if (clipped) maxOf(n.size.height, touch.height.toInt()) else touch.height.toInt()))
            }
        }
        if (visible && c.getOrNull(SemanticsProperties.LiveRegion) != null) live += label(n).ifBlank { n.children.joinToString(" ") { label(it) } }
        if (c.getOrNull(SemanticsProperties.Focused) == true && focused == null) focused = label(n)
        n.children.forEach(::walk)
    }
    walk(root)
    val small = controls.filter { device != "tv" && (it["width"].toString().toInt() < 48 || it["height"].toString().toInt() < 48) }
    val unlabeled = controls.filter { it["label"].toString() == "\"\"" }
    return kotlinx.serialization.json.buildJsonObject {
        put("device", kotlinx.serialization.json.JsonPrimitive(device))
        put("small", JsonArray(small)); put("unlabeled", JsonArray(unlabeled))
        put("live", JsonArray(live.map { kotlinx.serialization.json.JsonPrimitive(it) }))
        put("stop", kotlinx.serialization.json.JsonPrimitive(controls.any { it["label"].toString().trim('"').split(' ').first() in setOf("Stop", "Cancel") }))
        put("focused", kotlinx.serialization.json.JsonPrimitive(focused))
        put("controls", JsonArray(controls))
    }
}

private fun collectTexts(node: SemanticsNode, out: MutableList<kotlinx.serialization.json.JsonObject>) {
    val text = node.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }
        ?: node.config.getOrNull(SemanticsProperties.EditableText)?.text
    if (!text.isNullOrBlank()) {
        val layouts = ArrayList<TextLayoutResult>()
        node.config.getOrNull(SemanticsActions.GetTextLayoutResult)?.action?.invoke(layouts)
        val layout = layouts.firstOrNull()
        val origin = node.positionInRoot
        val clip = node.boundsInRoot
        if (clip.width > 0 && clip.height > 0) {
            var left = clip.left; var top = clip.top; var right = clip.right; var bottom = clip.bottom
            if (layout != null && layout.lineCount > 0) {
                left = Float.MAX_VALUE; right = -Float.MAX_VALUE
                for (line in 0 until layout.lineCount) {
                    left = minOf(left, origin.x + layout.getLineLeft(line))
                    right = maxOf(right, origin.x + layout.getLineRight(line))
                }
                // Centred text can be laid out wider than its node; keep the line inside the node.
                val width = right - left
                if (right > clip.right + 1 || left < clip.left - 1) {
                    left = clip.left + (clip.width - width).coerceAtLeast(0f) / 2
                    right = left + width
                }
                // A browser reports a text's glyph box, without the leading a line height adds.
                val leading = halfLeading(layout)
                top = origin.y + layout.getLineTop(0) + leading
                bottom = origin.y + layout.getLineBottom(layout.lineCount - 1) - leading
                left = left.coerceAtLeast(clip.left); right = right.coerceAtMost(clip.right)
                if (leading >= 0) { top = top.coerceAtLeast(clip.top); bottom = bottom.coerceAtMost(clip.bottom) }
            }
            val style = layout?.layoutInput?.style
            val family = style?.fontFamily?.toString().orEmpty()
            out.add(buildJsonObject {
                put("text", text.trim())
                put("x", left); put("y", top); put("w", right - left); put("h", bottom - top)
                style?.let {
                    put("size", it.fontSize.value)
                    put("weight", (it.fontWeight ?: FontWeight.Normal).weight)
                    put("family", if (family.contains("newsreader", true)) "Newsreader" else "Inter")
                    put("italic", it.fontStyle == androidx.compose.ui.text.font.FontStyle.Italic)
                    val c = it.color.toArgb()
                    put("color", "rgb(${(c shr 16) and 255}, ${(c shr 8) and 255}, ${c and 255})")
                }
            })
        }
    }
    node.children.forEach { collectTexts(it, out) }
}

private fun renderKitSheets(out: File) {
    for ((device, size) in sizes) {
        val tag = device.name.lowercase()
        for (mode in listOf(Mode.DARK, Mode.PAPER)) {
            val density = if (device == Device.TV) 1f else 2f
            val w = size.width
            val h = if (device == Device.TV) 1500 else 1700
            val scene = ImageComposeScene((w * density).toInt(), (h * density).toInt(), Density(density)) {
                WpTheme(device, mode) { KitSheet() }
            }
            var time = 0L
            repeat(12) { scene.render(time); time += 50_000_000; Thread.sleep(30) }
            File(out, "kit-$tag-${mode.name.lowercase()}.png").writeBytes(scene.render(time).encodeToData(EncodedImageFormat.PNG)!!.bytes)
            scene.close()
            println("rendered kit-$tag-${mode.name.lowercase()}")
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun KitSheet() {
    val gap = wp.sizes.spaceGapStack.dp
    Column(
        Modifier.fillMaxSize().background(wp.colors.canvas).padding(wp.sizes.spaceMarginX.dp, 32.dp),
        verticalArrangement = Arrangement.spacedBy(gap),
    ) {
        WpText("${wp.device.name.lowercase()} · ${wp.mode.name.lowercase()}", wp.sizes.typeSmallSize, wp.colors.text3)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            WpButton("Continue reading", {}, icon = WpIcons.play)
            WpButton("Details", {}, kind = ButtonKind.SECONDARY)
            WpButton("Later", {}, kind = ButtonKind.DIMMED)
            WpChip("Reading", true, {}, count = 4)
            WpChip("Finished", false, {}, count = 12)
            WpSwitch(true)
            WpSwitch(false)
            WpAvatar("Ada Lovelace")
        }
        WpSegmented(listOf("Publication", "Chronological", "Author"), 0, {})
        WpField(rememberTextFieldState(), "Search 412 series", Modifier.width(if (wp.isTv) 880.dp else 362.dp))
        Column(Modifier.width(if (wp.isTv) 880.dp else 362.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpListRow("Dune", "Frank Herbert, Chapter 7", {}, selected = true, cover = {})
            WpListRow("Middlemarch", "George Eliot, Chapter 2", {}, cover = {})
            WpSkeleton()
            WpSettingsRow("Text size", SettingTrailing.Chevron("Medium"), description = "Applies to every book", onClick = {})
            WpSettingsRow("Words follow the voice", SettingTrailing.Switch(true), onClick = {})
            WpProgress(0.38f, "Chapter 7, about 8 hours left")
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            WpCover("Dune")
            WpCover("Middlemarch", size = CoverSize.HERO)
            WpCard(Modifier.width(if (wp.isTv) 400.dp else 220.dp), label = "2 minute recap") {
                WpText("Chapter 6 in three moments.", wp.sizes.typeBodySize, wp.colors.text1, book = true)
            }
            if (!wp.isPhone) WpPopover("Sleep timer", listOf("End of chapter", "15 minutes", "30 minutes"), 0, {})
        }
        WpBanner("Offline. 2 notes will sync when you reconnect.")
        WpStateBlock(WpIcons.wifiOff, "Can’t reach your server", "Home Library isn’t answering. Your downloaded books still work.",
            primary = StateAction("Try again", {}), secondary = StateAction("Read offline", {}), footnote = "Last synced today at 9:41")
        val tabs = listOf(NavTab("home", "Home", WpIcons.house), NavTab("library", "Library", WpIcons.library),
            NavTab("search", "Search", WpIcons.search), NavTab("notebook", "Notebook", WpIcons.notebookPen))
        if (wp.isPhone) WpTabBar(tabs, "home", {}) else WpNavPill(tabs, "home", {})
    }
}

/**
 * The reader's Talk conversation (#55) against the simulated transport: one deliberate entry, the scope,
 * account, audio and text-only choice, an accessible status, and each way a session goes. Touch taps;
 * a keyboard (talk-keys) and the TV remote move focus and press Enter. Nothing may listen, play or move
 * the page without the reader asking.
 */
@OptIn(ExperimentalTestApi::class)
/**
 * The personal recap (#61). Its setup sends nothing until Recap; on TV the remote meets scope, length, perspective, then
 * Recap. A recap of the latest sitting, or one following Duncan, asks for exactly that scope and shows it, with what
 * was left out counted under "Not shown". A saved one reopened from Home sends nothing at all.
 */
private fun androidx.compose.ui.test.ComposeUiTest.recapSetupScene(key: String, name: String, model: AppModel, server: FakeServer) {
    val hasLabel = { label: String -> androidx.compose.ui.test.hasText(label) or androidx.compose.ui.test.hasContentDescription(label) }
    fun settle(times: Int = 4) = repeat(times) {
        androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
        mainClock.advanceTimeBy(150)
        waitForIdle()
    }
    fun sent() = server.log.count { it.endsWith("intelligence/prepare") || it.endsWith("intelligence/run") || it.endsWith("intelligence/restore") }
    fun exists(label: String) = onAllNodes(androidx.compose.ui.test.hasText(label, substring = true)).fetchSemanticsNodes().isNotEmpty()
    fun tap(label: String) {
        // The control itself, by its exact label: "Recap" is also the setup's heading and part of other text.
        val node = onAllNodes((hasLabel(label) or androidx.compose.ui.test.hasAnyDescendant(hasLabel(label))) and
            androidx.compose.ui.test.hasClickAction()).onFirst()
        runCatching { node.performScrollTo() }
        settle(2)
        node.performSemanticsAction(SemanticsActions.OnClick)
        settle(6)
    }
    if (key == "recap-setup-home") {
        check(exists("Saved recap")) { "$name: Home should show the saved recap" }
        tap("Saved recap")
        check(exists("Recap of chapters 4–7, following Duncan")) { "$name: the saved recap should keep its scope" }
        check(sent() == 0) { "$name: reopening a saved recap must send nothing, sent ${server.log}" }
        return
    }
    repeat(20) { if (!exists("What to cover")) settle(1) }
    check(exists("What to cover")) { "$name: a recap should start with its setup" }
    check(server.log.any { it.endsWith("recap-scopes") }) { "$name: the setup reads the reader's own history" }
    check(sent() == 0) { "$name: nothing may be prepared or sent before Recap, sent ${server.log}" }
    check(exists("Chapters 4–7 · Up to Chapter 7, ‘The Doorway’")) { "$name: the latest sitting should show its boundary" }
    if (key == "recap-setup") {
        if (!model.isTv) return
        fun focusedIn(labels: Set<String>) = labels.firstOrNull { label ->
            onAllNodes(androidx.compose.ui.test.isFocused() and (hasLabel(label) or androidx.compose.ui.test.hasAnyDescendant(hasLabel(label))))
                .fetchSemanticsNodes().isNotEmpty()
        }
        check(focusedIn(setOf("Since you last read")) != null) { "$name: the remote should start on the chosen scope" }
        for (row in listOf(setOf("Brief", "Detailed"), setOf("The book’s order", "Duncan", "Paul"), setOf("Recap"))) {
            onRoot().performKeyInput { pressKey(Key.DirectionDown) }
            settle(3)
            check(focusedIn(row) != null) { "$name: Down should reach one of $row next" }
        }
        check(sent() == 0) { "$name: moving through the setup sends nothing" }
        // Captured with the remote back on the chosen scope, as the setup opens.
        onAllNodes(hasLabel("Since you last read") and androidx.compose.ui.test.hasClickAction()).onFirst()
            .performSemanticsAction(SemanticsActions.RequestFocus)
        settle(3)
        return
    }
    if (key == "recap-setup-person") {
        tap("Duncan")
        tap("Detailed")
    }
    tap("Recap")
    repeat(30) { if (sent() < 2 || !exists("Since you last read")) settle(1) }
    val asked = checkNotNull(server.studied) { "$name: Recap should run the recap" }
    check(sent() == 2) { "$name: one preparation and one run, sent ${server.log}" }
    if (key == "recap-setup-since") {
        check(asked.from == 4 && asked.person == null && asked.depth == "quick" && asked.chapter == null) { "$name asked $asked" }
        check(exists("Since you last read · Chapters 4–7")) { "$name: the recap should show its scope" }
    } else {
        check(asked.from == 4 && asked.person == "Duncan" && asked.depth == "deep") { "$name asked $asked" }
        check(exists("Since you last read · Chapters 4–7 · Duncan")) { "$name: the recap should show whose side it follows" }
        check(exists("Not shown: 1 line the passages don’t support")) { "$name: a line left out should be counted" }
    }
}

private fun androidx.compose.ui.test.ComposeUiTest.talkScene(key: String, name: String, model: AppModel, server: FakeServer) {
    val voice = checkNotNull((model.platform as FakePlatform).simulated) { "$name has no simulated voice" }
    val keys = model.isTv || key == "talk-keys"
    val hasLabel = { label: String -> hasTextL(label) or hasContentDescriptionL(label) }
    // A TV frame is slow to draw, so its script runs four times faster to stay inside the test's minute.
    val pace = if (model.isTv) 4 else 1
    fun settle(millis: Long = 1_000) {
        repeat(maxOf(1, (millis / pace / 100).toInt())) {
            androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
            mainClock.advanceTimeBy(100)
        }
        waitForIdle()
    }
    fun node(label: String) = onAllNodes(hasLabel(label)).onFirst()
    fun focused(label: String) = onNode(androidx.compose.ui.test.isFocused() and (hasLabel(label) or
        androidx.compose.ui.test.hasAnyDescendant(hasLabel(label)))).assertExists("$name: focus should be on $label")
    fun press(label: String) {
        val target = node(label).assertIsDisplayed()
        if (keys) {
            target.performSemanticsAction(SemanticsActions.RequestFocus)
            settle(200)
            focused(label)
            onRoot().performKeyInput { pressKey(Key.Enter) }
        } else target.performClick()
        settle()
    }
    // Where the page is before Talk, to check it never moves.
    val opening = hasTextL("Behind him the door opened", substring = true)
    fun pageTop() = onAllNodes(opening).fetchSemanticsNodes().firstOrNull()?.boundsInRoot?.top
    if (System.getenv("WP_TALK_TREE") != null) println(onRoot(useUnmergedTree = false).printToString(4))
    val before = pageTop()
    sceneCheck(voice.opened == 0) { "$name connected before Talk" }

    press("Talk")
    settle(800)
    sceneCheck(voice.opened == 1 && "listen" !in voice.log && !voice.hearing && !voice.audible) { "$name: Talk must only connect: ${voice.log}" }
    val audio = if (model.isTv) "TV speakers" else "This device's speaker"
    for (label in listOf("Scope: This book only", "Account: Sample account", "Audio: $audio", "Spoken answers", "Text only", "End conversation"))
        node(label).assertIsDisplayed()
    // The status is a live region, so a screen reader announces each change.
    val status = onAllNodes(hasTextL("Ready. Choose Speak to ask about this passage.")).onFirst().assertIsDisplayed()
    sceneCheck(status.fetchSemanticsNode().config.getOrNull(SemanticsProperties.LiveRegion) != null) { "$name: the status is not announced" }
    if (keys) focused("Speak")

    when (key) {
        "talk-answering", "talk-still" -> {
            press("Speak")
            settle(2_000)
            sceneCheck(voice.audible) { "$name should be answering aloud: ${voice.log}" }
            node("Answering aloud. Stop interrupts.").assertIsDisplayed()
            if (keys) focused("Stop")
            // Reduce Motion holds the activity dots still. The test clock suspends infinite animations, so
            // the scene checks the preference reaches the panel; the capture shows the still dots.
            sceneCheck(model.reduceMotion == (key == "talk-still")) { "$name: Reduce Motion is ${model.reduceMotion}" }
        }
        "talk-listening" -> {
            // While the microphone is live the panel says so in words, beside the system's own indicator (#170).
            press("Speak")
            settle(300)
            check(voice.hearing) { "$name should be listening: ${voice.log}" }
            node("Microphone on").assertIsDisplayed()
            node("Listening.").assertIsDisplayed()
            if (keys) focused("Stop listening")
        }
        "talk-dropped" -> {
            press("Speak")
            settle(2_000)
            node("Connection lost. Nothing will play until you reconnect.").assertIsDisplayed()
            sceneCheck(onAllNodes(hasTextL("Connection lost", substring = true)).fetchSemanticsNodes()
                .any { it.config.getOrNull(SemanticsProperties.LiveRegion) == androidx.compose.ui.semantics.LiveRegionMode.Assertive })
            if (keys) focused("Reconnect")
            settle(5_000)
            sceneCheck(!voice.audible && voice.opened == 1) { "$name resumed on its own: ${voice.log}" }
        }
        "talk-text" -> {
            press("Text only")
            node("Audio: Off, text only").assertIsDisplayed()
            onAllNodes(androidx.compose.ui.test.hasSetTextAction()).onFirst()
                .performSemanticsAction(SemanticsActions.SetText) { it(androidx.compose.ui.text.AnnotatedString("Who is Mara waiting for?")) }
            settle(300)
            press("Send")
            settle(3_000)
            sceneCheck("audio" !in voice.log && !voice.audible) { "$name played audio in text only: ${voice.log}" }
            node("You: Who is Mara waiting for?").assertIsDisplayed()
        }
        "talk-denied" -> {
            press("Speak")
            settle(600)
            node("Microphone access was denied. You can keep going by typing.").assertIsDisplayed()
            sceneCheck(onAllNodes(hasLabel("Speak")).fetchSemanticsNodes().isEmpty()) { "$name still offers Speak" }
            onAllNodes(androidx.compose.ui.test.hasSetTextAction()).onFirst().assertIsDisplayed()
        }
        "talk-leave" -> {
            // Leaving the book mid-answer ends the session; nothing plays on the book's page.
            press("Speak")
            settle(2_000)
            sceneCheck(voice.audible)
            runOnUiThread { model.open(wordperch.ui.screens.Route.Book("75", "Dune")) }
            settle(1_000)
            sceneCheck(voice.log.last() == "close" && !voice.audible && !voice.hearing) { "$name kept the session after leaving: ${voice.log}" }
            sceneCheck(onAllNodes(hasLabel("End conversation")).fetchSemanticsNodes().isEmpty())
            settle(3_000)
            sceneCheck(voice.opened == 1 && !voice.audible) { "$name reopened after leaving: ${voice.log}" }
        }
        "talk-keys", "talk-end" -> {
            press("Speak")
            settle(4_000)
            node("Ready for a follow-up. Choose Speak when you are.").assertIsDisplayed()
            if (keys) focused("Speak")
            // Escape on a keyboard, Back on a remote; a tap on End on a touch screen.
            if (keys) { onRoot().performKeyInput { pressKey(Key.Escape) }; settle() } else press("End conversation")
            settle(600)
            sceneCheck(onAllNodes(hasLabel("End conversation")).fetchSemanticsNodes().isEmpty()) { "$name: the conversation stayed open" }
            sceneCheck(voice.log.last() == "close" && !voice.audible && !voice.hearing) { "$name: the session stayed open: ${voice.log}" }
            node("Talk").assertIsDisplayed()
            if (keys) focused("Talk")
            settle(3_000)
            sceneCheck(voice.opened == 1 && !voice.audible) { "$name reopened after End: ${voice.log}" }
            // The panel is ended in place: Back now leaves the controls, as before Talk.
        }
    }
    // With the panel closed, the same paragraph sits where it was. (While open, the panel quotes it.)
    if (key in setOf("talk-keys", "talk-end")) sceneCheck(pageTop() == before) { "$name moved the page: $before -> ${pageTop()}" }
}

/**
 * Suggest changes from a selection in Notes (#63), on synthetic notes. Touch taps; note-proposal-keys
 * moves focus and presses Enter. Selecting, opening the review, scrolling and Reject ask for nothing
 * and change nothing; only Suggest changes asks, once, and only included changes are applied.
 */
@OptIn(ExperimentalTestApi::class)
private fun androidx.compose.ui.test.ComposeUiTest.proposalScene(key: String, name: String, model: AppModel, server: FakeServer) {
    val notes = checkNotNull(server.proposals) { "$name has no proposal notes" }
    val proposer = checkNotNull((model.platform as FakePlatform).noteProposer) { "$name has no proposer" }
    val keys = key == "note-proposal-keys"
    val hasLabel = { label: String -> hasTextL(label, substring = true) or hasContentDescriptionL(label) }
    fun settle(millis: Long = 800) {
        var calm = 0
        var steps = 0
        // At least [millis], then until the server has been quiet for a moment.
        while (steps < millis / 100 || calm < 6 && steps < 100) {
            Thread.sleep(20)
            androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
            mainClock.advanceTimeBy(100)
            waitForIdle()
            steps++
            calm = if (server.quiet()) calm + 1 else 0
        }
    }
    fun node(label: String) = onAllNodes(hasLabel(label)).onFirst()
    /** Scrolls a node into view where it sits in a scrolling column; toolbars don't scroll. */
    fun androidx.compose.ui.test.SemanticsNodeInteraction.shown() = apply { runCatching { performScrollTo() } }
    fun press(label: String) {
        val target = onAllNodes(androidx.compose.ui.test.hasClickAction() and hasLabel(label)).onFirst()
        target.shown()
        settle(300)
        target.assertIsDisplayed().assertIsEnabled()
        if (keys) {
            target.performSemanticsAction(SemanticsActions.RequestFocus)
            settle(200)
            onNode(androidx.compose.ui.test.isFocused() and (hasLabel(label) or androidx.compose.ui.test.hasAnyDescendant(hasLabel(label))))
                .assertExists("$name: focus should be on $label")
            onRoot().performKeyInput { pressKey(Key.Enter) }
        } else {
            // A finger on what the reader sees: the part of the control inside the scrolled page.
            val box = target.fetchSemanticsNode().boundsInRoot
            val view = onRoot().fetchSemanticsNode().boundsInRoot
            val y = (minOf(box.bottom, view.bottom) + maxOf(box.top, view.top)) / 2 - box.top
            target.performTouchInput { click(androidx.compose.ui.geometry.Offset(width / 2f, y)) }
        }
        settle()
    }
    fun on(label: String) = onAllNodes(androidx.compose.ui.test.hasClickAction() and hasLabel(label)).onFirst().fetchSemanticsNode().config.getOrNull(SemanticsProperties.ToggleableState)
    val original = notes.ids().associateWith { notes.body(it) }
    fun untouched(why: String) = sceneCheck(notes.mutations.isEmpty() && notes.ids().all { notes.body(it) == original[it] }) {
        "$name: $why changed notes: ${notes.mutations}"
    }

    press("Select notes")
    press("Why does the lamp go dark?")
    press("The keeper relights the lamp")
    sceneCheck(on("Why does the lamp go dark?") == androidx.compose.ui.state.ToggleableState.On) { "$name: first note not selected" }
    node("2 selected").assertIsDisplayed()
    untouched("selecting")
    sceneCheck(proposer.asked == 0) { "$name: selecting asked for a suggestion" }
    if (key == "note-proposal-select") return

    press("Suggest for 2")
    node("Selected  ·  2 notes  ·  $PROPOSAL_BOOK  ·  Chapters 2 and 10").assertIsDisplayed()
    val before = if (key == "note-proposal-rejected") "sends the 2 selected notes and their passages to Sample model"
        else "reads only the 2 selected notes, on this device"
    node(before).assertExists()
    // Opening the review and moving around it asks for nothing.
    node("She climbed the stairs").shown()
    settle(300)
    sceneCheck(proposer.asked == 0) { "$name: opening the review asked for a suggestion" }
    if (key == "note-proposal-ready") { node("Suggest changes").shown(); node("Selected").shown(); return }

    press("Suggest changes")
    sceneCheck(proposer.asked == 1) { "$name: Suggest changes asked ${proposer.asked} times" }
    untouched("suggesting")
    if (key == "note-proposal-rejected") {
        node("Not shown").shown().assertIsDisplayed()
        node("WordPerch has no way to show this kind of change.").assertExists()
        node("Its answer isn’t in the notes it cites.").assertExists()
        onAllNodes(hasTextL("the harbour master", substring = true)).onFirst().assertDoesNotExist()
        node("Sample model read the 2 selected notes").assertExists()
        node("Its answer isn’t in the notes it cites.").shown()
        sceneCheck(proposer.asked == 1)
        return
    }
    node("Link two notes").assertExists()
    node("Apply 0 changes").assertExists()
    if (key == "note-proposal") { node("Suggested by").shown(); settle(300); return }
    if (key == "note-proposal-text") {
        press("Show as text")
        node("Suggested changes for 2 notes").assertIsDisplayed()
        node("1. Link").assertExists()
        untouched("the text view")
        return
    }
    if (key == "note-proposal-reject") {
        press("Reject")
        node("Nothing changed.").assertExists()
        node("Select notes").assertIsDisplayed()
        untouched("Reject")
        sceneCheck(proposer.asked == 1)
        return
    }

    press("Link two notes")
    sceneCheck(on("Link two notes") == androidx.compose.ui.state.ToggleableState.On) { "$name: Link not included" }
    untouched("including a change")
    press("Apply 1 change")
    val tagged = "Why does the lamp go dark? #lamp"
    when (key) {
        "note-proposal-offline" -> {
            node("Not applied yet").assertExists()
            node("Try again").assertExists()
            sceneCheck(notes.ids().all { notes.body(it) == original[it] }) { "$name: an interrupted change left a partial edit" }
            node("Link two notes").shown()
        }
        "note-proposal-conflict", "note-proposal-resolved" -> {
            val newer = "Why does the lamp go dark? I think the oil ran out."
            node("This note changed after you selected it.").shown().assertIsDisplayed()
            node("Keep it as it is").shown()
            sceneCheck(notes.body("p1") == newer) { "$name: the newer words were replaced: ${notes.body("p1")}" }
            if (key == "note-proposal-resolved") {
                press("Add to the newer version")
                sceneCheck(notes.body("p1") == "$newer #lamp") { "$name: ${notes.body("p1")} ${notes.mutations}" }
                node("Applied").shown().assertIsDisplayed()
            }
        }
        else -> {
            sceneCheck(notes.body("p1") == tagged && notes.body("p2") == "The keeper relights the lamp. #light #lamp") {
                "$name: ${notes.body("p1")} / ${notes.body("p2")}"
            }
            sceneCheck(notes.mutations == listOf("PATCH notes/p1", "PATCH notes/p2")) { "$name: ${notes.mutations}" }
            sceneCheck(notes.body("p3") == original["p3"] && notes.ids().size == 3) { "$name: an unchosen change was applied" }
            node("Applied").shown().assertIsDisplayed()
            if (key == "note-proposal-undone") {
                press("Undo")
                sceneCheck(notes.ids().all { notes.body(it) == original[it] }) { "$name: Undo left ${notes.body("p1")}" }
                node("Undone").shown().assertIsDisplayed()
            } else node("Undo").shown().assertIsDisplayed()
        }
    }
    sceneCheck(proposer.asked == 1) { "$name: applying asked again" }
}

/**
 * The tab bar's promises (#103). "tab-place": Library keeps a book opened from it, and its scroll,
 * while the reader is in Notes. "tab-top": tapping Home while on it scrolls the page and its shelves
 * back to the start; on a TV the remote's focus stays on the tab and Down still reaches the featured book.
 */
private fun androidx.compose.ui.test.ComposeUiTest.tabScene(key: String, name: String, model: AppModel) {
    fun settle(millis: Long = 1_200) {
        repeat((millis / 100).toInt()) {
            androidx.compose.runtime.snapshots.Snapshot.sendApplyNotifications()
            mainClock.advanceTimeBy(100)
            waitForIdle()
        }
    }
    val role = androidx.compose.ui.test.SemanticsMatcher.expectValue(SemanticsProperties.Role, androidx.compose.ui.semantics.Role.Tab)
    fun tab(label: String) = onNode(role and (hasTextL(label) or hasContentDescriptionL(label)))
    fun tap(label: String) {
        tab(label).assertIsDisplayed().performSemanticsAction(SemanticsActions.OnClick)
        settle()
    }
    fun scrollers(vertical: Boolean) = onAllNodes(androidx.compose.ui.test.hasScrollAction()).fetchSemanticsNodes().filter {
        it.config.getOrNull(if (vertical) SemanticsProperties.VerticalScrollAxisRange else SemanticsProperties.HorizontalScrollAxisRange) != null
    }
    // The page's own scroll: the tallest vertical scroller on screen.
    fun page() = scrollers(true).maxByOrNull { it.boundsInRoot.height } ?: error("$name: no scrolling page")
    fun offset(node: SemanticsNode, vertical: Boolean = true) =
        node.config[if (vertical) SemanticsProperties.VerticalScrollAxisRange else SemanticsProperties.HorizontalScrollAxisRange].value()
    fun scroll(node: SemanticsNode, x: Float, y: Float) {
        onNode(androidx.compose.ui.test.SemanticsMatcher("node ${node.id}") { it.id == node.id })
            .performSemanticsAction(SemanticsActions.ScrollBy) { it(x, y) }
        settle(400)
    }
    fun stack() = model.stack.toList()
    if (model.isTv) {
        // Select Home on the tab bar while Home shows: focus stays on the tab, and the page is at its top.
        tab("Home").performSemanticsAction(SemanticsActions.RequestFocus)
        settle(400)
        tab("Home").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Enter) }
        settle()
        tab("Home").assertIsFocused()
        sceneCheck(stack() == listOf(Route.Home())) { "$name: selecting Home again should stay on Home, not ${stack()}" }
        sceneCheck(model.tabAnnouncement == "Home, top") { "$name: selecting Home again should say \"Home, top\", not ${model.tabAnnouncement}" }
        sceneCheck(offset(page()) == 0f) { "$name: Home should be at its top, not ${offset(page())}" }
        // The featured book is still the way down from the tab bar (#120).
        onRoot().performKeyInput { pressKey(Key.DirectionDown) }
        settle()
        sceneCheck(onAllNodes(androidx.compose.ui.test.isFocused() and role).fetchSemanticsNodes().isEmpty()) { "$name: Down from the tab bar should reach the featured book" }
        return
    }
    if (key == "tab-top") {
        scroll(page(), 0f, 600f)
        val shelf = scrollers(false).firstOrNull { it.boundsInRoot.top >= 0f }
        shelf?.let { scroll(it, 240f, 0f) }
        val down = offset(page())
        sceneCheck(down > 0f) { "$name: Home should scroll for this check" }
        // A book opened from Home, then Home again: back to its root, still where it was scrolled.
        runOnUiThread { model.open(Route.Book("75", "Dune")) }
        settle()
        runOnUiThread { model.tab("home") }
        settle()
        sceneCheck(stack() == listOf(Route.Home())) { "$name: Home again from a book should return to Home's root, not ${stack()}" }
        sceneCheck(model.tabAnnouncement == "Home") { "$name: returning to the root should say \"Home\", not ${model.tabAnnouncement}" }
        sceneCheck(kotlin.math.abs(offset(page()) - down) < 2f) { "$name: Home should keep its scroll ($down) going back to its root, not ${offset(page())}" }
        // On the root, the tab bar's Home scrolls to the top and brings the shelves back to their start.
        tap("Home")
        sceneCheck(offset(page()) == 0f) { "$name: tapping Home on Home should scroll to the top, not ${offset(page())}" }
        sceneCheck(model.tabAnnouncement == "Home, top") { "$name: tapping Home on Home should say \"Home, top\", not ${model.tabAnnouncement}" }
        val shelves = scrollers(false).map { offset(it, vertical = false) }
        sceneCheck(shelves.all { it == 0f }) { "$name: Home's shelves should be back at their start, not $shelves" }
        return
    }
    // tab-place: scroll the library, open a book from it, then leave for Notes as the reader's menu does.
    scroll(page(), 0f, 500f)
    val down = offset(page())
    sceneCheck(down > 0f) { "$name: Library should scroll for this check" }
    val book = Route.Book("75", "Dune")
    runOnUiThread { model.open(book) }
    settle()
    runOnUiThread { model.tab("notebook") }
    settle()
    sceneCheck(stack() == listOf(Route.Home("notebook"))) { "$name: Notebook should open at its root, not ${stack()}" }
    // Library on the tab bar comes back to the book, and Back to the library where it was scrolled.
    tap("Library")
    sceneCheck(stack() == listOf(Route.Home("library"), book)) { "$name: Library should come back to the book left open, not ${stack()}" }
    runOnUiThread { model.back() }
    settle()
    sceneCheck(stack() == listOf(Route.Home("library"))) { "$name: Back should return to the library, not ${stack()}" }
    sceneCheck(kotlin.math.abs(offset(page()) - down) < 2f) { "$name: Library should keep its scroll ($down), not ${offset(page())}" }
    // Notebook and back on the tab bar keep the scroll too; Library again on Library goes to the top.
    tap("Notebook")
    tap("Library")
    sceneCheck(kotlin.math.abs(offset(page()) - down) < 2f) { "$name: Library should keep its scroll ($down) across tabs, not ${offset(page())}" }
    tap("Library")
    sceneCheck(offset(page()) == 0f) { "$name: tapping Library on Library should scroll to the top, not ${offset(page())}" }
    // Back from another tab's root goes Home.
    runOnUiThread { model.back() }
    settle()
    sceneCheck(stack() == listOf(Route.Home())) { "$name: Back from Library should go Home, not ${stack()}" }
}

/** Whether a back swipe is under way and uncovering the screen beneath (#102). */
private fun swiping(model: AppModel) = model.swipe.active && model.swipe.preview != null
/** Whether Settings shows its section as a page of its own, a step for Back (a phone). */
private fun sectionPage(model: AppModel) = model.backStepWants?.invoke() == true
