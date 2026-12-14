package wordperch.ui.screens

import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.LocalGlass
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.WpAmbientBackdrop
import wordperch.ui.kit.WpText
import wordperch.ui.kit.WpTheme
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.rememberAmbient
import wordperch.ui.kit.rememberWpGlass
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlassSource
import wordperch.ui.screens.library.AuthorsScreen
import wordperch.ui.screens.library.BookScreen
import wordperch.ui.screens.library.FinishedScreen
import wordperch.ui.screens.library.InboxButton
import wordperch.ui.screens.library.InboxScreen
import wordperch.ui.screens.library.LibraryScreen
import wordperch.ui.screens.library.ReaderHomeScreen
import wordperch.ui.screens.library.SearchScreen
import wordperch.ui.screens.library.SeriesScreen
import wordperch.ui.screens.library.ShelfScreen
import wordperch.ui.screens.library.TvHomeScreen
import wordperch.ui.screens.library.TvInboxPopover
import wordperch.ui.screens.notebook.ExportScreen
import wordperch.ui.screens.notebook.FinishNoteScreen
import wordperch.ui.screens.notebook.NoteHistoryScreen
import wordperch.ui.screens.notebook.NoteSuggestionsScreen
import wordperch.ui.screens.notebook.NotebookScreen
import wordperch.ui.screens.notebook.noteOwner
import wordperch.ui.screens.reader.PlaceNotesScreen
import wordperch.ui.screens.reader.ReaderScreen
import wordperch.ui.screens.settings.SettingsScreen
import wordperch.ui.screens.setup.AdminScreen
import wordperch.ui.screens.setup.ConnectScreen
import wordperch.ui.screens.setup.FinishOnWebScreen
import wordperch.ui.screens.setup.PairScreen
import wordperch.ui.screens.setup.SetupScreen
import wordperch.ui.screens.setup.SignInScreen
import wordperch.ui.screens.setup.WelcomeScreen
import wordperch.ui.screens.setup.needsWelcome
import wordperch.ui.screens.study.AskScreen
import wordperch.ui.screens.study.DebriefScreen
import wordperch.ui.screens.study.ReaderWithAsk
import wordperch.ui.screens.tv.RemoteScreen
import wordperch.ui.screens.tv.TvSearchScreen
import wordperch.ui.tokens.Device
import wordperch.ui.tokens.Motion

/** The whole app. Each platform supplies a [Platform] and hands system Back to [AppModel.back]. */
@Composable
fun WordPerchApp(model: AppModel) {
    DisposableEffect(model) { onDispose(model.watchMotion()) }
    // The reader's language, kept by their server so it follows them to each device (#139).
    LaunchedEffect(model.client, model.session) {
        val client = model.client ?: return@LaunchedEffect
        val session = model.session ?: return@LaunchedEffect
        runCatching { client.preferences(session is Session.Display) }.getOrNull()?.get("ui.language")?.let(model::languageFromServer)
    }
    wordperch.ui.screens.i18n.ProvideLanguage(model.language) {
        CompositionLocalProvider(wordperch.ui.kit.LocalSheetDismiss provides { model.back() }, wordperch.ui.kit.LocalBackLayers provides model.layers) {
            TvCanvas(model.platform.device == Device.TV) { App(model) }
        }
    }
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
    androidx.compose.runtime.DisposableEffect(model) {
        val unsubscribe = (model.platform.store as? SharedQueueStore)?.watchQueues(model::queueChanged)
        onDispose { unsubscribe?.invoke() }
    }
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
    if (model.route !is Route.Reader) LaunchedEffect(model.mode) {
        model.platform.systemBarContrast(model.mode == wordperch.ui.tokens.Mode.PAPER)
    }
    WpTheme(model.platform.device, model.mode, model.boldText, model.reduceMotion, model.access) {
        BoxWithConstraints(
            Modifier.fillMaxSize().background(wp.colors.canvas).onPreviewKeyEvent { event ->
                // Escape on a keyboard, like Back on a remote, goes back a screen.
                if (event.type == KeyEventType.KeyUp && event.key == Key.Escape) model.back()
                else if (event.type == KeyEventType.KeyDown && event.key == Key.F && (event.isCtrlPressed || event.isMetaPressed)) {
                    model.onFind?.let { it(); true } ?: false
                } else if (event.type == KeyEventType.KeyDown && model.route is Route.Reader &&
                    model.closeOverlay == null && model.askPane == null && !event.isCtrlPressed && !event.isMetaPressed) {
                    model.playbackKey?.invoke(event.key) ?: false
                } else false
            },
        ) {
            val shortPhone = wp.isPhone && maxHeight < 540.dp && maxWidth >= 520.dp
            CompositionLocalProvider(LocalShortPhone provides shortPhone) {
                val current = model.route
                val navGlass = rememberWpGlass()
                val holder = androidx.compose.runtime.key(model.noteOwner()) {
                    rememberSaveableStateHolder()
                }
                // Each kept screen's saved state, such as its scroll, lasts as long as its place in a tab (#103).
                val provided = remember(holder) { mutableSetOf<String>() }
                val live = model.liveEntryKeys()
                LaunchedEffect(holder, live) {
                    provided.filter { it !in live }.forEach { holder.removeState(it); provided.remove(it) }
                }
                val content = remember { FocusRequester() }
                val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
                val insets = if (model.isTv) Modifier else Modifier.windowInsetsPadding(safe)
                val route = if (model.starting && model.client != null) Route.Home() else current
                val nav = (route as? Route.Home)?.takeUnless {
                    // On a tablet or the web a sheet's scrim covers the screen, and the navigation drawn above
                    // it goes too. A phone's tab bar stays, since hiding it would move the screen under the
                    // sheet, and a TV's stays out of the remote's reach behind the sheet's focus.
                    model.hideNavigation || model.bookMenu != null || (model.layers.sheets > 0 && !wp.isPhone && !model.isTv) ||
                        (it.tab == "home" && model.needsWelcome()) ||
                        ((wp.isPhone || model.isTv) && it.tab in setOf("settings", "inbox"))
                }
                val record = current is Route.Home || current is Route.Book || current is Route.Shelf
                val wantsResume = wp.isPhone && !shortPhone && model.style.value.resume &&
                    (nav?.tab == "library" || (nav?.tab == "home" && model.homeScrolled))
                val dismissed = remember(nav?.tab, model.nowReading?.id, wantsResume) { mutableStateOf(false) }
                val resumeVisible = wantsResume && !dismissed.value && model.nowReading != null && maxHeight >= 560.dp
                val space = when {
                    !wp.isPhone || nav == null -> Modifier
                    shortPhone -> Modifier.padding(start = 80.dp)
                    else -> Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Bottom))
                        .padding(bottom = ((if (model.style.value.labels) 76 else 68) + if (resumeVisible) 65 else 0).dp)
                }
                // A note can hide the tab bar a frame after opening. With no entry
                // animation WebKit may otherwise keep drawing a bar that no longer takes taps.
                val viewport = if (wp.reduceMotion && !wp.isTv)
                    Modifier.presentOnChange(model.hideNavigation, current, maxWidth, maxHeight) else Modifier
                // A swipe from the leading edge goes back (#102) where the app runs its own (iPhone, iPad).
                val swipeScope = rememberCoroutineScope()
                DisposableEffect(swipeScope) { model.swipe.scope = swipeScope; onDispose { model.swipe.scope = null } }
                val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
                val swipe = if (model.platform.swipesBack && !model.isTv) Modifier.edgeSwipe(model.swipe, rtl, swipeScope) else Modifier
                Box(viewport.fillMaxSize().then(space).then(swipe).then(if (record && !wp.a11y.solid) Modifier.wpGlassSource(navGlass) else Modifier)) {
                    model.coverPositions.Stage(model, current) { current, moving ->
                        val art = remember { ScreenArt() }
                        art.book?.let { WpAmbientBackdrop(rememberAmbient(rememberCover(model, it)), quiet = art.quiet) }
                        // Reduce Motion keeps the fade and drops the rise and scale (#75).
                        val quiet = wp.reduceMotion
                        val opening = remember(current) { Animatable(if (moving || current is Route.Reader) 1f else 0f) }
                        LaunchedEffect(opening, quiet) {
                            if (moving) opening.snapTo(1f)
                            else if (quiet) opening.animateTo(1f, tween(Motion.FADE))
                            else opening.animateTo(1f, spring(Motion.SETTLE, Motion.SCREEN))
                        }
                        val padding = when {
                            current is Route.Reader -> Modifier
                            // These screens host a bottom sheet outside their inset content.
                            wp.isPhone && (current is Route.Book || current is Route.Admin || current is Route.Home && current.tab == "settings") ->
                                Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Top))
                            // An open note draws its tint up to the top edge and keeps its own content clear of the status bar.
                            wp.isPhone && current is Route.Home && current.tab == "notebook" && model.hideNavigation ->
                                Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal))
                            wp.isPhone && record -> Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                            else -> insets
                        }
                        Box(Modifier.fillMaxSize().then(padding)
                            .then(if (current === model.route) Modifier.focusRequester(content) else Modifier).focusGroup().graphicsLayer {
                                val amount = 1f - opening.value.coerceIn(0f, 1f)
                                alpha = 1f - amount
                                if (!quiet) {
                                    translationY = amount * (if (current is Route.Home) 10.dp else 22.dp).toPx()
                                    if (current is Route.Book) { scaleX = 1f - amount * 0.032f; scaleY = scaleX }
                                }
                            }) {
                            CompositionLocalProvider(LocalScreenArt provides art) {
                                if (model.starting) { if (model.client != null) HomeSkeleton() }
                                else {
                                    // Taken while the screen is in the stack, so a screen leaving keeps its state to the end of its motion.
                                    val kept = remember(current) { model.entryKey(current)?.takeIf { keepsState(model, current) } }
                                    if (kept != null) {
                                        provided += kept
                                        holder.SaveableStateProvider(kept) { Screen(model, current) }
                                    } else Screen(model, current)
                                }
                            }
                        }
                    }
                }
                // The bar arrives and leaves with the screen it belongs to, fading rather than appearing or
                // vanishing on the first frame (#75). While it leaves it takes no taps, focus or reading.
                var leavingNav by remember { mutableStateOf<Route.Home?>(null) }
                val presence = remember { Animatable(0f) }
                LaunchedEffect(nav) {
                    if (nav != null) { leavingNav = nav; presence.animateTo(1f, tween(Motion.FADE)) }
                    else { presence.animateTo(0f, tween(Motion.QUICK)); leavingNav = null }
                }
                val drawn = nav ?: leavingNav
                if (drawn != null) {
                    val gone = if (nav != null) Modifier else Modifier.clearAndSetSemantics { }.focusProperties { canFocus = false }
                        .pointerInput(Unit) {
                            awaitPointerEventScope {
                                while (true) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
                            }
                        }
                    Box(Modifier.matchParentSize().then(gone).graphicsLayer { alpha = presence.value }) {
                        CompositionLocalProvider(LocalGlass provides navGlass) { Navigation(model, drawn, content, safe, resumeVisible) { dismissed.value = true } }
                    }
                }
                model.tabAnnouncement?.let { TabAnnouncement(it) { model.tabAnnouncement = null } }
                if (model.isTv && model.tvInbox) TvInboxPopover(model)
                model.aboutAnswer?.let { id -> key(id) { wordperch.ui.screens.study.AboutAnswer(model, id) } }
                if (model.aiActivityOpen) wordperch.ui.screens.ai.AiActivitySheet(model)
                wordperch.ui.kit.ReturnFocus(model.layers, model.route)
                model.notice?.let { NoticeBar(it, { model.notice = null }, Modifier.align(Alignment.BottomCenter).then(insets)) }
            }
        }
    }
}

/**
 * The screens whose saved state (scroll, chosen filters) comes back with them: a tab's browsing
 * screens for a reader, and Notes everywhere. The reader opens at the saved place on its own.
 */
private fun keepsState(model: AppModel, route: Route): Boolean =
    route is Route.Home && route.tab == "notebook" ||
        !model.isTv && model.session is Session.Reader && (route is Route.Home || route is Route.Shelf || route is Route.Book)

/** Tells a screen reader what tapping the tab already showing did, such as "Library, top". */
@Composable
private fun TabAnnouncement(text: String, done: () -> Unit) {
    LaunchedEffect(text) { kotlinx.coroutines.delay(3000); done() }
    Box(Modifier.semantics { liveRegion = LiveRegionMode.Polite; contentDescription = text })
}

/** Keep the content beside the cutout while a phone sheet can cover the whole width. */
@Composable
internal fun Modifier.phoneContentInsets(): Modifier = if (wp.isPhone) windowInsetsPadding(
    (LocalSafeInsets.current ?: WindowInsets.safeDrawing).only(WindowInsetsSides.Horizontal)
) else this

/** A landscape IME can leave less than 180 dp for the editor and its actions. */
@Composable
internal fun shortTyping(): Boolean = LocalShortPhone.current && WindowInsets.ime.getBottom(LocalDensity.current) > 0

/** Compact height is measured in the app viewport, including the Playground frame. */
internal val LocalShortPhone = androidx.compose.runtime.compositionLocalOf { false }

@Composable
private fun Screen(model: AppModel, route: Route) {
    when (route) {
        Route.Connect -> ConnectScreen(model)
        Route.SignIn -> SignInScreen(model)
        Route.Pair -> PairScreen(model)
        is Route.Book -> BookScreen(model, route)
        is Route.Reader -> ReaderWithAsk(model) { ReaderScreen(model, route) }
        is Route.Shelf -> ShelfScreen(model, route)
        is Route.Ask -> AskScreen(model, route)
        is Route.Chat -> wordperch.ui.screens.ai.ChatScreen(model, route)
        is Route.Finished -> FinishedScreen(model, route)
        Route.Setup -> SetupScreen(model)
        is Route.FinishOnWeb -> FinishOnWebScreen(model, route.address)
        is Route.Admin -> AdminScreen(model, route)
        is Route.Remote -> RemoteScreen(model, route)
        is Route.FinishNote -> FinishNoteScreen(model, route.draftId)
        Route.NoteSuggestions -> NoteSuggestionsScreen(model)
        is Route.Export -> ExportScreen(model, route)
        is Route.Debrief -> DebriefScreen(model, route)
        is Route.NoteHistory -> NoteHistoryScreen(model, route)
        is Route.NoteProposal -> wordperch.ui.screens.notebook.NoteProposalScreen(model, route)
        is Route.PlaceNotes -> PlaceNotesScreen(model, route)
        is Route.Home -> when {
            route.tab == "settings" -> SettingsScreen(model)
            route.tab == "inbox" -> InboxScreen(model)
            route.tab == "notebook" -> NotebookScreen(model)
            route.tab == "chats" -> wordperch.ui.screens.ai.ChatsScreen(model)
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
private fun androidx.compose.foundation.layout.BoxScope.Navigation(model: AppModel, route: Route.Home, content: FocusRequester, safe: WindowInsets, resumeVisible: Boolean, dismiss: () -> Unit) {
    // From the navigation, the arrow toward the screen enters it.
    val toTop = Modifier.focusProperties { up = content }
    val toBottom = Modifier.focusProperties { down = content }
    val name = model.readerName ?: (model.session as? Session.Reader)?.profile?.name.orEmpty()
    val tab = if (route.tab == "settings" || route.tab == "inbox") "" else navTab(route.tab)
    when (wp.device) {
        Device.PHONE -> {
            PhoneNavigation(model, tab, safe, toTop, resumeVisible, dismiss)
        }
        Device.TV -> Row(
            Modifier.align(Alignment.TopCenter).padding(top = 56.dp, start = 90.dp, end = 90.dp).fillMaxWidth().then(toBottom),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Spacer(Modifier.weight(1f))
            TopNav(model, tab)
            Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
                wordperch.ui.screens.ai.AiIndicator(model)
                InboxButton(model)
                AccountButton(name, { model.tab("settings") })
            }
        }
        else -> BoxWithConstraints(Modifier.align(Alignment.TopCenter).fillMaxWidth().windowInsetsPadding(safe).padding(top = 16.dp).then(toBottom)) {
            // The places sit in the middle where there's room, as the prototype has them; on a narrower window (a small
            // tablet upright, a narrow browser) they move to the start so they never run into the buttons at the end.
            val roomy = maxWidth >= 960.dp
            val bell = maxWidth >= 720.dp
            TopNav(model, tab, Modifier.align(if (roomy) Alignment.Center else Alignment.CenterStart).padding(start = if (roomy) 0.dp else 20.dp),
                compact = maxWidth < 840.dp, tight = maxWidth < 620.dp)
            Row(Modifier.align(Alignment.CenterEnd).padding(end = if (roomy) 40.dp else 20.dp), horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically) {
                wordperch.ui.screens.ai.AiIndicator(model)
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
        .widthIn(max = if (tv) 900.dp else 560.dp).pullToDismiss(dismiss).clip(RoundedCornerShape(if (tv) 18.dp else 14.dp)).background(c.raised)
        .semantics { liveRegion = LiveRegionMode.Polite }.clickable(onClick = dismiss)
        .padding(horizontal = if (tv) 32.dp else 18.dp, vertical = if (tv) 20.dp else 12.dp)) {
        WpText(text, if (tv) 26f else 15f, c.text1, maxLines = 3)
    }
}
