package wordperch.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import wordperch.ui.kit.WpText
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.foundation.focusGroup
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.foundation.layout.height
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.WpTheme
import wordperch.ui.kit.WpAmbientBackdrop
import wordperch.ui.kit.rememberAmbient
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.staticCompositionLocalOf
import wordperch.ui.kit.wp
import wordperch.ui.tokens.Device

/**
 * The safe area the app keeps clear of system bars. Null means the platform's own; the catalog
 * renderer sets the prototype's status bar and home indicator here.
 */
val LocalSafeInsets = staticCompositionLocalOf<WindowInsets?> { null }

/** The whole app. Each platform supplies a [Platform] and hands system Back to [AppModel.back]. */
@Composable
fun WordPerchApp(model: AppModel) {
    TvCanvas(model.platform.device == Device.TV) { App(model) }
}

/**
 * TV tokens are drawn for a 1920-point-wide canvas, as on tvOS. Android TV reports a smaller
 * density-independent width (960 at 1080p), so on TV the density is set to make the screen 1920
 * units wide whatever the panel's resolution.
 */
@Composable
fun TvCanvas(tv: Boolean, content: @Composable () -> Unit) {
    if (!tv) return content()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val scale = constraints.maxWidth / 1920f
        CompositionLocalProvider(LocalDensity provides Density(scale, 1f)) { content() }
    }
}

@Composable
private fun App(model: AppModel) {
    // A paired TV tells the server what it shows, so the reader's phone can follow it and act as its remote.
    val display = model.session is Session.Display
    LaunchedEffect(model.client, display) {
        val client = model.client ?: return@LaunchedEffect
        if (display && model.isTv) model.tvNow.link(client)
    }
    // The reader's phone can ask the TV to open a book (F-12): the TV opens it at the reader's saved place.
    LaunchedEffect(model.client, display) {
        val client = model.client ?: return@LaunchedEffect
        if (!display || !model.isTv) return@LaunchedEffect
        model.tvNow.commands.collect { action ->
            val id = action.removePrefix("open:").takeIf { action.startsWith("open:") } ?: return@collect
            if ((model.route as? Route.Reader)?.id == id) return@collect
            val title = runCatching { client.displayDetail(id).book.title }.getOrNull() ?: return@collect
            model.open(Route.Reader(id, title))
        }
    }
    // While the app is open, look for news every few minutes so alerts this device allows can show (F-20).
    val reader = model.session is Session.Reader
    LaunchedEffect(model.client, reader) {
        val client = model.client ?: return@LaunchedEffect
        if (!reader || !model.platform.canAlert) return@LaunchedEffect
        while (true) {
            kotlinx.coroutines.delay(180_000)
            runCatching { client.inbox() }.getOrNull()?.let { box ->
                model.inboxUnread = box.unread
                model.alerts.raise(box.items, model.route is Route.Reader)
            }
        }
    }
    WpTheme(model.platform.device, model.mode, model.boldText, model.reduceMotion, model.access) {
        Box(
            Modifier.fillMaxSize().background(wp.colors.canvas).onPreviewKeyEvent { event ->
                // Escape on a keyboard, like Back on a remote, goes back a screen.
                if (event.type == KeyEventType.KeyUp && event.key == Key.Escape) model.back()
                else if (event.type == KeyEventType.KeyDown && event.key == Key.F && (event.isCtrlPressed || event.isMetaPressed)) {
                    model.onFind?.let { it(); true } ?: false
                } else false
            },
        ) {
            val backdrop = model.backdrop
            if (backdrop != null) WpAmbientBackdrop(rememberAmbient(rememberCover(model, backdrop)), quiet = model.backdropQuiet)
            // The reader is edge to edge in its own page colour, under the status bar and home indicator too.
            if (model.route is Route.Reader && !model.isTv) Box(Modifier.fillMaxSize().background(wp.colors.canvas))
            // The screen is one focus group, so the remote can move from the navigation into it even
            // though the screen's scrolling column starts under the floating navigation.
            val content = remember { FocusRequester() }
            val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
            val insets = if (model.isTv) Modifier else Modifier.windowInsetsPadding(safe)
            Box(Modifier.fillMaxSize().then(insets).focusRequester(content).focusGroup()) {
                // With a saved server the app nearly always opens on the home: show its shape at once
                // rather than a blank screen while the server answers.
                if (model.starting) { if (model.client != null) HomeSkeleton() } else Screen(model)
            }
            val current = model.route
            val route = if (model.starting && model.client != null) Route.Home() else current
            // TV settings fill the screen like the system's own; Back returns to the shelf.
            // First launch's Welcome stands alone, with no navigation to tap past it.
            val welcome = route is Route.Home && route.tab !in setOf("settings", "inbox", "notebook", "series", "authors", "library", "search") && model.needsWelcome()
            if (route is Route.Home && !welcome && !(model.isTv && route.tab in setOf("settings", "notebook", "inbox"))) Navigation(model, route, content, safe)
            if (model.isTv && model.tvInbox) TvInboxPopover(model)
            model.notice?.let { NoticeBar(it, { model.notice = null }, Modifier.align(Alignment.BottomCenter).then(insets)) }
        }
    }
}

@Composable
private fun Screen(model: AppModel) {
    when (val route = model.route) {
        Route.Connect -> ConnectScreen(model)
        Route.SignIn -> SignInScreen(model)
        Route.Pair -> PairScreen(model)
        is Route.Book -> BookScreen(model, route)
        is Route.Reader -> ReaderWithAsk(model) { ReaderScreen(model, route) }
        is Route.Shelf -> ShelfScreen(model, route)
        is Route.Ask -> AskScreen(model, route)
        is Route.Finished -> FinishedScreen(model, route)
        Route.Setup -> SetupScreen(model)
        is Route.Admin -> AdminScreen(model, route)
        is Route.Remote -> RemoteScreen(model, route)
        is Route.FinishNote -> FinishNoteScreen(model, route.draftId)
        Route.NoteSuggestions -> NoteSuggestionsScreen(model)
        is Route.Export -> ExportScreen(model, route)
        is Route.Debrief -> DebriefScreen(model, route)
        is Route.NoteHistory -> NoteHistoryScreen(model, route)
        is Route.PlaceNotes -> PlaceNotesScreen(model, route)
        is Route.Home -> when {
            route.tab == "settings" -> SettingsScreen(model)
            route.tab == "inbox" -> InboxScreen(model)
            route.tab == "notebook" -> NotebookScreen(model)
            route.tab == "series" -> SeriesScreen(model)
            route.tab == "authors" -> AuthorsScreen(model)
            model.isTv && route.tab == "library" -> LibraryScreen(model)
            model.isTv && route.tab == "search" -> TvSearchScreen(model)
            model.isTv -> TvHomeScreen(model)
            route.tab == "library" -> LibraryScreen(model)
            route.tab == "search" -> SearchScreen(model)
            else -> if (model.needsWelcome()) WelcomeScreen(model) {} else ReaderHomeScreen(model)
        }
    }
}

@Composable
private fun androidx.compose.foundation.layout.BoxScope.Navigation(model: AppModel, route: Route.Home, content: FocusRequester, safe: WindowInsets) {
    // From the navigation, the arrow toward the screen enters it.
    val toTop = Modifier.focusProperties { up = content }
    val toBottom = Modifier.focusProperties { down = content }
    val name = model.readerName ?: (model.session as? Session.Reader)?.profile?.name.orEmpty()
    val tab = if (route.tab == "settings" || route.tab == "inbox") "" else route.tab
    when (wp.device) {
        Device.PHONE -> {
            // Content fades out under the floating tab bar.
            val canvas = wp.colors.canvas
            Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(190.dp).background(
                Brush.verticalGradient(0f to canvas.copy(alpha = 0f), 0.55f to canvas.copy(alpha = 0.95f), 1f to canvas)))
            // As in the prototype: the tabs at the left, and the microphone on its own at the right
            // where the device can listen.
            Row(Modifier.align(Alignment.BottomCenter).fillMaxWidth().windowInsetsPadding(safe).padding(horizontal = 20.dp).then(toTop),
                horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                PhoneTabBar(tab, model::tab)
                ListenButton(model::voice)
            }
        }
        Device.TV -> Row(
            Modifier.align(Alignment.TopCenter).padding(top = 56.dp, start = 90.dp, end = 90.dp).fillMaxWidth().then(toBottom),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Spacer(Modifier.weight(1f))
            TopNav(tab, model::tab, onListen = model::voice)
            Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
                InboxButton(model)
                AccountButton(name, { model.tab("settings") })
            }
        }
        else -> BoxWithConstraints(Modifier.align(Alignment.TopCenter).fillMaxWidth().windowInsetsPadding(safe).padding(top = 16.dp).then(toBottom)) {
            // The places sit in the middle where there's room, as the prototype has them; on a narrower window (a small
            // tablet upright, a narrow browser) they move to the start so they never run into the buttons at the end.
            val roomy = maxWidth >= 840.dp
            val bell = maxWidth >= 720.dp
            TopNav(tab, model::tab, Modifier.align(if (roomy) Alignment.Center else Alignment.CenterStart).padding(start = if (roomy) 0.dp else 20.dp),
                onListen = model::voice)
            Row(Modifier.align(Alignment.CenterEnd).padding(end = if (roomy) 40.dp else 20.dp), horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically) {
                // The Inbox is also in Settings, so the bell gives way first when there's no room for it.
                if (bell) InboxButton(model)
                AccountButton(name, { model.tab("settings") })
            }
        }
    }
}

/** A short message at the foot of the screen that clears itself after a few seconds, or when tapped. */
@Composable
private fun NoticeBar(text: String, dismiss: () -> Unit, modifier: Modifier = Modifier) {
    LaunchedEffect(text) { kotlinx.coroutines.delay(5000); dismiss() }
    val c = wp.colors
    val tv = wp.isTv
    Box(modifier.padding(bottom = if (tv) 64.dp else if (wp.isPhone) 96.dp else 32.dp, start = 20.dp, end = 20.dp)
        .widthIn(max = if (tv) 900.dp else 560.dp).clip(RoundedCornerShape(if (tv) 18.dp else 14.dp)).background(c.raised)
        .semantics { liveRegion = LiveRegionMode.Polite }.clickable(onClick = dismiss)
        .padding(horizontal = if (tv) 32.dp else 18.dp, vertical = if (tv) 20.dp else 12.dp)) {
        WpText(text, if (tv) 26f else 15f, c.text1, maxLines = 3)
    }
}
