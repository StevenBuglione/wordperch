import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/api/models.g.dart' show HomeHighlight;
import '../data/browse.dart';
import '../data/catalog.dart';
import '../data/films.dart' show VideoCard;
import '../data/late_letters.dart';
import '../data/plays_here.dart';
import '../data/reading_settings.dart';
import '../data/system_shelf.dart';
import '../data/tv_people.dart';
import '../domain/ai_account.dart';
import '../domain/chat_attachment.dart';
import '../domain/personalization.dart';
import '../domain/reader_citation.dart';
import '../domain/study_shortcuts.dart';
import '../kit.dart';
import '../speech/format_check.dart';
import '../ui/couch/resume_key.dart';
import '../ui/said_afresh.dart';
import 'activity_page.dart';
import 'again.dart';
import 'ask.dart';
import 'awake.dart';
import 'book_route.dart';
import 'chat/ask_workspace.dart';
import 'chat/chat_words.dart';
import 'chats/projects.dart';
import 'chats/rooms.dart';
import 'chats/stage.dart';
import 'climb.dart';
import 'collection_chrome.dart';
import 'components.dart';
import 'composer/dock.dart';
import 'composer/hub.dart';
import 'composer/listening_capsule.dart';
import 'composer/page.dart';
import 'composer/switch.dart';
import 'couch/account.dart';
import 'couch/activity.dart';
import 'couch/chats.dart';
import 'couch/news.dart';
import 'couch/notes.dart';
import 'couch/settings.dart';
import 'couch/talk_page.dart';
import 'desktop_escape.dart';
import 'destinations.dart';
import 'details.dart';
import 'device_style.dart';
import 'devices/tv_question.dart';
import 'download_watch.dart';
import 'front/couch/going_on.dart';
import 'front/couch/library.dart';
import 'front/couch/linked_cover.dart';
import 'front/couch/search.dart';
import 'front/couch/shell.dart';
import 'front/reading_button.dart';
import 'front/sideways.dart';
import 'guest/host.dart';
import 'held_book.dart';
import 'held_place.dart';
import 'highlights/view.dart';
import 'i18n/language.dart';
import 'inbox.dart';
import 'intelligence/activity_button.dart';
import 'library_session.dart';
import 'listening/heard_book.dart';
import 'listening/heard_door.dart';
import 'listening/play_book.dart';
import 'listening_dock.dart';
import 'live/call_strip.dart';
import 'lock/scope.dart';
import 'mini_player.dart';
import 'nested_phone_bar.dart';
import 'notebook.dart';
import 'notebook/doors.dart';
import 'notebook/page/view.dart' show openNotePage;
import 'notebook/stage.dart';
import 'notebook_views.dart';
import 'notes/queue_words.dart';
import 'notes/writing.dart';
import 'over_reader.dart';
import 'pages_ahead.dart';
import 'player_pull.dart';
import 'primary_bar.dart';
import 'reader_exit.dart';
import 'reader_settings.dart';
import 'reading_lift.dart';
import 'reading_page.dart';
import 'reading_session.dart';
import 'ready_chapter.dart';
import 'remote/handed.dart';
import 'remote/offering.dart';
import 'remote_screen.dart';
import 'resume_strip.dart';
import 'search/library_tab.dart';
import 'search/search_route.dart';
import 'search_groups.dart';
import 'session_host.dart';
import 'settings/account_menu.dart';
import 'settings/frame.dart';
import 'settings/heading.dart';
import 'shelf_player.dart';
import 'shelves.dart';
import 'sound_host.dart';
import 'step_aside.dart';
import 'still_heard.dart';
import 'tab_places.dart';
import 'tablet_sidebar.dart';
import 'tv/dock.dart';
import 'tv/heard_dock.dart';
import 'tv/playing.dart';
import 'tv_link.dart';
import 'tv_type_hint.dart';
import 'voice/reader_hands.dart' show ReaderPlace;
import 'watch/film_run.dart';
import 'watch/film_strip.dart';
import 'watch/held_film.dart';
import 'watch/open.dart' show openFilm, openRun, playFilm, watchOnTv;
import 'watch/run_strip.dart';
import 'wide/ask_field.dart';
import 'wide/chats.dart';
import 'wide/column.dart';
import 'wide/composer_turn.dart';
import 'wide/frame.dart';
import 'wide/room.dart';
import 'wide/settings.dart';
import 'wide/settings_frame.dart';
import 'wide/steps.dart';
import 'workspace_control.dart';
import 'workspace_frame.dart';
import 'workspace_links.dart';

class Workspace extends StatefulWidget {
  const Workspace(
    this.access,
    this.reader,
    this.exit, {
    super.key,
    required this.safeBottom,
    this.takePair,
    this.takeAgent,
    this.takeHandoff,
    this.initial = ReaderLocation.home,
  });
  final Access access;
  final ReaderIdentity reader;
  final VoidCallback exit;
  final double safeBottom;
  final String? Function()? takePair, takeAgent;
  final SignInLink? Function()? takeHandoff;
  final ReaderLocation initial;
  @override
  State<Workspace> createState() => _Workspace();
}

class _Workspace extends State<Workspace> implements WorkspaceControl {
  @override
  ListeningItem? get reading => listening.item;
  @override
  void listen(CatalogBook book) => unawaited(hear(book));
  @override
  void stopListening() => unawaited(listening.finish());
  @override
  void showChat() => tab(Destination.ask);

  late final session = LibrarySession(widget.access, widget.reader);
  Timer? watcher;
  static const _inbox = MethodChannel('wordperch/inbox');
  bool get _android =>
      !widget.access.browser &&
      !session.api.isDisplay &&
      defaultTargetPlatform == TargetPlatform.android;
  late final _lock = AppLockScope.of(context);
  Future<void> takeInbox() async {
    try {
      await _lock?.whenOpen();
      final open = await _inbox.invokeMethod<bool>('take');
      if (open == true && mounted) {
        await links.visit(const ReaderLocation(['inbox']));
      }
    } on MissingPluginException catch (_) {}
  }

  ReaderNavigation? routes;
  late final links = WorkspaceLinks(
    context,
    session,
    open,
    read,
    (book) => (book.heard?.playable ?? false) && !session.api.isDisplay
        ? openHeard(book)
        : hear(book),
    selectLink,
    askLink,
    settings,
    framedSettings,
    collectionBar,
  );
  final search = SearchRoute();
  final listening = ListeningDock();
  final calling = ValueNotifier(false);
  bool _offers = false;
  TvOffering? _offering;
  TvTurns? _turns;
  late final shelfChanges = Listenable.merge([
    listening,
    session.readingSpot,
    calling,
    if (!session.api.isDisplay) ...[
      session.tvOffer,
      session.lastFilm,
      session.filmRun,
    ],
  ]);

  void called() {
    calling.value = _hub?.live.on.value ?? false;
    changedSpot();
  }

  late final _pages = PagesAhead(context, session);
  final LateLetters? _letters = LateLetters.here;

  void changedSpot() {
    if (mounted) setState(() {});
  }

  void wrote() {
    if (calling.value) changedSpot();
  }

  final dockKey = GlobalKey();
  Destination? searchOrigin;
  bool sidebar = false;
  ChatHub? _hub;
  ChatHub get hub => _hub ??=
      ChatHub(
          context,
          session,
          resumes: true,
          opened: rememberChat,
          read: read,
          listen: (book, from) => unawaited(hear(book, null, from)),
          notes: notesDoors,
        )
        ..live.on.addListener(called)
        ..desk.writing.addListener(wrote);
  ChatRooms? _rooms;
  ChatRooms get rooms => _rooms ??= ChatRooms(hub.desk);

  void composeChat() {
    final composer = newChatOn(context);
    if (!showingHistory) {
      if (composer) hub.desk.writing.value = true;
      return tab(Destination.ask);
    }
    if (composer) rooms.resume();
    showingHistory = false;
    tab(Destination.ask, reopen: true);
  }

  final places = TabPlaces();

  String placeOf(Destination tab) =>
      tab == Destination.library && search.searching ? 'search' : tab.id;

  void returnTo(String tab, VoidCallback go) {
    final pages = places.take(tab);
    go();
    if (pages != null) TabPlaces.back(Navigator.of(context), pages);
  }

  void _forget(List<Route<dynamic>> gone) {
    for (final route in gone) {
      if (route.settings.arguments case final ReaderLocation place
          when place.key == 'book') {
        return setState(() => removedBook = place);
      }
    }
  }

  void leavePages({required bool keeps}) {
    session.filmRun.value?.stow();
    final nav = Navigator.of(context), above = routes?.above ?? const [];
    if (routes case final routes?
        when keeps && !routes.covered.value && !displayOf(context).couch) {
      if (places.leave(nav, placeOf(selected), routes)) {
        if (displayOf(context).mobile) _forget(above);
        return;
      }
    }
    nav.popUntil((route) => route.isFirst);
  }

  void climbOut() {
    session.filmRun.value?.stow();
    final nav = Navigator.of(context), above = routes?.above ?? const [];
    if (above.length > 1 && above.last.isCurrent) {
      final between = above.sublist(0, above.length - 1);
      if (displayOf(context).mobile) _forget(between);
      between.forEach(nav.removeRoute);
    }
    nav.popUntil((route) => route.isFirst);
  }

  void selectAbove(Destination next) {
    if (displayOf(context).couch) {
      leavePages(keeps: false);
      return _turnTo(next, climbs: false);
    }
    final again =
        selected == next && !(next == Destination.library && search.searching);
    if (!again) {
      leavePages(keeps: true);
      return selectTab(next);
    }
    climbOut();
    if (next == Destination.notebook) notebookFront();
    announce(context, next.title(context.words));
  }

  void selectTab(Destination next) {
    final again = selected == next && !session.api.isDisplay;
    final leaves = next == Destination.library && search.searching;
    if (again && !leaves) return _turnTo(next);
    final waits = next == Destination.ask && places.holds(next.id);
    returnTo(next.id, () => waits ? tab(next) : _turnTo(next));
  }

  Future<void> startProject(String name, List<CatalogBook> books) async {
    final top = Navigator.of(context);
    final made = await newProject(
      top.context,
      rooms,
      name: name,
      books: [for (final book in books) (id: book.id, title: book.title)],
    );
    if (made == null || !mounted) return;
    top.popUntil((route) => route.isFirst);
    showingHistory = true;
    tab(Destination.ask);
    rooms.enter(ProjectRoom(made));
  }

  void _turnTo(Destination next, {bool climbs = true}) {
    final again = selected == next && !session.api.isDisplay;
    if (next == Destination.ask &&
        displayOf(context).mobile &&
        !session.api.isDisplay &&
        (!again || showingHistory || newChatOn(context))) {
      return composeChat();
    }
    if (next == Destination.ask && again && !showingHistory) {
      hub.desk.writing.value = true;
      return;
    }
    if (again && !search.searching) {
      final front = next == Destination.notebook && notebookFront() || !climbs;
      if (!front) {
        climb(context);
        if (next == Destination.home) homeShelves.startAgain();
      }
      final title = next.title(context.words);
      announce(context, front ? title : context.words.appTabTop(title));
      return;
    }
    if (next == Destination.library && search.searching) {
      selectLink(const ReaderLocation(['library']));
    } else {
      tab(next);
    }
  }

  bool notebookFront() {
    if (!pagedNotes) return false;
    final deep = olderNotes || highlights;
    if (deep) showOlderNotes(false);
    return notebookStage.currentState?.front() == true || deep;
  }

  void searchAbove() {
    final here = selected == Destination.library && search.searching;
    here ? climbOut() : leavePages(keeps: true);
    findBooks();
  }

  void showNavigation(BuildContext source, {bool above = false}) {
    final d = displayOf(source);
    if (!d.panelLayout || d.sidePanels && !above) {
      if (above) leavePages(keeps: false);
      setState(() => sidebar = above || !sidebar);
      return;
    }
    unawaited(
      showTabletSidebar(
        source,
        prefs:
            StyleScope.of(source)?.settings.chrome ?? Personalization.defaults,
        chats: widget.reader.canAsk,
        selected: selected,
        searching: selected == Destination.library && search.searching,
        select: above ? selectAbove : selectTab,
        search: above ? searchAbove : findBooks,
        account: () {
          if (above) leavePages(keeps: false);
          unawaited(profile());
        },
      ),
    );
  }

  void findBooks() {
    if (search.searching) {
      if (selected != Destination.library) {
        returnTo('search', () => tab(Destination.library));
      }
      return;
    }
    returnTo('search', () => selectLink(const ReaderLocation(['search'])));
  }

  bool highlights = false;
  final homeScroll = ScrollController();
  final homeShelves = SidewaysPlaces();
  final resume = FocusNode(debugLabel: 'Home primary');
  late final homeTab = FocusNode(
    debugLabel: 'Home tab',
    onKeyEvent: (node, event) {
      if (event is! KeyDownEvent ||
          event.logicalKey != LogicalKeyboardKey.arrowDown ||
          selected != Destination.home ||
          resume.context == null ||
          !resume.canRequestFocus) {
        return KeyEventResult.ignored;
      }
      resume.requestFocus();
      return KeyEventResult.handled;
    },
  );
  final highlightsFocus = FocusNode(debugLabel: 'Notebook highlights');
  late final notebookTab = FocusNode(
    debugLabel: 'Notebook tab',
    onKeyEvent: (node, event) {
      if (event is KeyDownEvent &&
          event.logicalKey == LogicalKeyboardKey.arrowDown &&
          selected == Destination.notebook &&
          highlightsFocus.context != null &&
          highlightsFocus.canRequestFocus) {
        highlightsFocus.requestFocus();
        return KeyEventResult.handled;
      }
      return KeyEventResult.ignored;
    },
  );

  final pageStack = GlobalKey();
  ReaderLocation? removedBook;
  bool inspectingNote = false, notebookBusy = false;
  final notebookKey = GlobalKey<NotebookPageState>();
  final couchChats = GlobalKey<CouchChatsState>();
  final couchNotes = GlobalKey<CouchNotesState>();
  final notebookStage = GlobalKey<NotebookStageState>();
  bool olderNotes = false;
  bool get pagedNotes => displayOf(context).mobile && !session.api.isDisplay;
  bool wasPaged = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    session.speak(
      Localizations.localeOf(context).languageCode,
      StyleScope.pace(context).wpm,
    );
    final paged = pagedNotes;
    if (paged && !wasPaged && notebookKey.currentState?.expanded == true) {
      olderNotes = true;
    }
    wasPaged = paged;
    _offerTv(on: paged);
    if (!session.api.isDisplay) _turns ??= TvTurns(session, _navigator);
    _sharing = SessionHost.peopleOf(context)?..leaving = _leaveTv;
    _pages.ask();
  }

  TvPeople? _sharing;

  Future<void> _leaveTv() async {
    await door.rest();
    final docked = listening.item?.player;
    docked?.pause();
    await docked?.save();
  }

  NavigatorState? _navigator() => mounted ? Navigator.of(context) : null;

  void showOlderNotes(bool show) {
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      olderNotes = show;
      if (!show) highlights = inspectingNote = notebookBusy = false;
    });
    routes?.root(address(Destination.notebook));
  }

  void openKeptNote(String id) {
    showOlderNotes(true);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(notebookKey.currentState?.show(id));
    });
  }

  void openStudyNote({bool due = false, SavedTarget? saved}) {
    if (displayOf(context).couch) {
      tab(Destination.notebook);
      if (saved == null) return;
      return WidgetsBinding.instance.addPostFrameCallback(
        (_) => unawaited(couchNotes.currentState?.show(saved.id)),
      );
    }
    setHighlights(false);
    setState(() => olderNotes = due || saved != null);
    tab(Destination.notebook);
    if (!due && saved == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && selected == Destination.notebook && !highlights) {
        unawaited(notebookKey.currentState?.shortcut(due: due, saved: saved));
      }
    });
  }

  final highlightView = GlobalKey<HighlightViewState>();
  void setHighlights(bool value) {
    if (value == highlights) return;
    inspectingNote = false;
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() => highlights = value);
    routes?.root(address(Destination.notebook));
  }

  Future<void> openHighlight(Json item) async {
    final id = item['bookId'] as String;
    final href = item['href'] as String;
    final book = CatalogBook.fromJson(
      (await session.catalog.details(id))['book'] as Json,
    );
    if (!mounted ||
        !highlights ||
        selected != Destination.notebook ||
        book.id != id) {
      return;
    }
    await read(
      book,
      href,
      session.api.isDisplay
          ? ReaderCitation(id, href, item['quote'] as String)
          : null,
    );
  }

  bool showingHistory = false;
  String? activeChat;

  void showHistory(bool show) {
    setState(() => showingHistory = show);
    routes?.root(address(Destination.ask));
  }

  void rememberChat(String id) {
    activeChat = id;
    if (selected == Destination.ask && !showingHistory) {
      routes?.root(address(selected));
    }
  }

  void leaveSearch() {
    final from = searchOrigin;
    if (from != null && from != Destination.library) {
      search.leave();
      searchOrigin = null;
      tab(from, reopen: true);
      return;
    }
    if (!search.returnHome) {
      selectLink(const ReaderLocation(['library']));
      return;
    }
    search.leave();
    tab(Destination.home);
  }

  Future<void> openShelved(String id) async {
    try {
      final book = id.isEmpty
          ? (await session.home).askBook
          : await session.catalog.book(id);
      if (mounted && book != null) await read(book);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  void selectLink(ReaderLocation link) {
    switch (link.key) {
      case 'authors':
      case 'series':
        tab(Destination.byId(link.key), reopen: true);
      case 'library':
      case 'search':
        if (link.key == 'search') {
          if (!search.searching) searchOrigin = selected;
          search.enter(link.id ?? '', fromHome: selected == Destination.home);
        } else {
          searchOrigin = null;
          search.leave();
        }
        tab(Destination.library, reopen: true);
      case 'notebook':
      case 'highlights':
        highlights = link.key == 'highlights';
        tab(Destination.notebook, reopen: true);
      default:
        tab(Destination.home);
    }
  }

  void askLink(ReaderLocation link, CatalogBook? book) {
    if (link.key == 'chats' || book == null) {
      showingHistory = link.key == 'chats';
      tab(Destination.ask, reopen: true);
      if (showingHistory && link.id != null) unawaited(openChat(link.id));
      return;
    }
    tab(Destination.home);
    final draft = link.parts.length > 2 ? link.parts.skip(2).join(':') : null;
    unawaited(openChat(null, book: book, question: draft));
  }

  Future<void> openChat(
    String? id, {
    CatalogBook? book,
    String? question,
    bool askNow = false,
    ChatAttachment? about,
  }) async {
    if (!widget.reader.canAsk) return;
    if (newChatOn(context)) {
      final location = id == null
          ? ReaderLocation(['ask', ?book?.id])
          : ReaderLocation(['chats', id]);
      if (Navigator.of(context).canPop()) {
        await showPage<void>(
          context,
          ChatRoute(
            session,
            thread: id,
            book: book,
            question: question,
            askNow: askNow,
            about: about,
          ),
          location: location,
        );
        return;
      }
      if (showingHistory) showHistory(false);
      tab(Destination.ask);
      await hub.start(
        id,
        book: book,
        question: question,
        askNow: askNow,
        about: about,
      );
      return;
    }
    if (displayOf(context).couch) {
      return openCouchTalk(
        context,
        session,
        thread: id,
        book: book,
        question: question,
      );
    }
    await showPage<void>(
      context,
      Scaffold(
        backgroundColor: displayOf(context).mobile
            ? Tones.of(context).navigationCanvas
            : null,
        body: SafeArea(
          child: AskPage(
            session,
            thread: id,
            book: book,
            question: question,
            askNow: askNow,
            header: true,
            onThread: (saved) =>
                routes?.current(ReaderLocation(['chats', saved])),
          ),
        ),
      ),
      location: id == null
          ? ReaderLocation(['ask', ?book?.id])
          : ReaderLocation(['chats', id]),
    );
  }

  ReaderLocation address(Destination value) => switch (value) {
    Destination.home => ReaderLocation.home,
    Destination.series || Destination.authors => ReaderLocation([
      value.id,
    ], value.title(context.words)),
    Destination.library => search.location,
    Destination.notebook => ReaderLocation([
      highlights ? 'highlights' : 'notebook',
    ]),
    Destination.ask =>
      showingHistory
          ? const ReaderLocation(['chats'])
          : activeChat == null
          ? const ReaderLocation(['ask'])
          : ReaderLocation(['chats', activeChat!]),
  };

  @override
  void initState() {
    super.initState();
    if (!session.api.isDisplay) recallMenu();
    session.readingSpot
      ..addListener(changedSpot)
      ..addListener(_pages.ask);
    _letters?.addListener(_pages.ask);
    if (!session.api.isDisplay) {
      session.lastFilm.addListener(changedSpot);
      session.filmRun.addListener(changedSpot);
    }
    session.sounding
      ..follow(listening, calling)
      ..addListener(heardBook);
    heardInChats.addListener(changedSpot);
    sounds?.desk.value = (session: session, calling: calling, bar: shelfPlayer);
    session.elsewhere.watch();
    session.api.onChanged = session.elsewhere.made;
    _back = AppLifecycleListener(
      onHide: session.elsewhere.left,
      onShow: () {
        unawaited(session.elsewhere.returned());
        unawaited(session.alerts.returned());
      },
    );
    session.openAddedBooks();
    if (!session.api.isDisplay) unawaited(session.alerts.start());
    session.resumePending((notice) {
      if (mounted) toast(context, queueNotice(context.words, notice));
    });
    unheardFormats.addListener(_heardFormats);
    FormatCheck.whenNeeded();
    _watch = DownloadWatch.of(session.downloads?.keeper, () => context.words);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      routes = ReaderNavigation.of(context);
      routes?.visit = links.visit;
      if (_android) {
        _inbox.setMethodCallHandler((call) async {
          if (call.method == 'open') await takeInbox();
        });
        unawaited(takeInbox());
      }
      if (!session.api.isDisplay) {
        unawaited(
          const SystemShelf().listen(openShelved, ready: _lock?.whenOpen),
        );
      }
      final prefs = StyleScope.of(context)?.settings.chrome;
      if (widget.initial.key == 'home' &&
          prefs != null &&
          prefs.start != 'home' &&
          !session.offline) {
        tab(Destination.byId(prefs.start));
      }
      if (!widget.access.browser) return;
      routes?.root(address(selected));
      final scan = widget.takePair?.call();
      final handoff = widget.takeHandoff?.call();
      final agent = widget.takeAgent?.call();
      if (handoff != null && widget.reader.canAsk) {
        unawaited(
          links.visit(
            const ReaderLocation(['settings', 'intelligence']),
            handoff: handoff,
          ),
        );
      } else if (scan != null) {
        unawaited(
          links.visit(
            const ReaderLocation(['settings', 'devices']),
            scan: scan,
          ),
        );
      } else if (agent != null) {
        session.access.agentCode = agent;
        unawaited(links.visit(const ReaderLocation(['admin', 'keys'])));
      } else if (widget.initial.key != 'home') {
        unawaited(links.visit(widget.initial));
      }
    });
    session
      ..readBook = ((book) => unawaited(read(book)))
      ..readAgain = ((book, {way}) => unawaited(again(book, way)))
      ..readNext = ((book, way) => unawaited(readNext(book, way)))
      ..putDown = listening.putDown
      ..showBook = open
      ..openNote = ((context, id) =>
          unawaited(openNotePage(context, notesDoors(), id: id)))
      ..searchFor = searchFor;
    session.readFrom = (book, {place, way}) =>
        unawaited(read(book, place, null, false, null, null, null, null, way));
    session.takeHanded = (tv) =>
        unawaited(openHanded(context, session, tv, notesDoors()));
    session
      ..playRecording = ((book) {
        if (listening.saving || door.open) return false;
        unawaited(playRecording(book));
        return true;
      })
      ..openListening = openListening
      ..followRecording = door.follow;
    session.catchUpOn = (book) => unawaited(catchUp(book));
    if (widget.reader.canAsk && !session.api.isDisplay) {
      session.startProject = (name, books) =>
          unawaited(startProject(name, books));
    }
    session.backAtBook = () {
      unawaited(session.closeFilm());
      if (listening.setDown()) setState(() {});
    };
    session.keepDocked = (book) async {
      final item = listening.item;
      if (item == null || item.book.id != book) return false;
      final played = item.player.canPause;
      item.player.pause();
      try {
        await item.player.save();
      } on ApiFailure catch (_) {}
      return played;
    };
    if (widget.access.api.isDisplay) {
      final tv = session.tv = TvLink(
        session.api,
        session.onTv,
        openOnTv,
        shows: widget.reader.canAsk && !session.offline,
        goHome: () => unawaited(homeOnTv()),
        films: session.filmOnTv,
        watch: (work) =>
            watchOnTv(context, session, work, open, home: homeOnTv),
      );
      tv
        ..known = (() => session.elsewhere.marks.known)
        ..changed = session.elsewhere.heard
        ..start();
      guests = GuestHost(
        session,
        tv.guest,
        () => mounted ? Navigator.of(context) : null,
      );
      typeHint = TvTypeHint(
        tv.typing,
        () => mounted ? Overlay.maybeOf(context, rootOverlay: true) : null,
      );
      watcher = Timer.periodic(const Duration(minutes: 1), (_) async {
        try {
          final current = await widget.access.restore();
          if (mounted && current?.id != widget.reader.id) widget.exit();
          await session.waiting?.send();
        } on Object catch (_) {}
      });
    }
  }

  late final AppLifecycleListener _back;
  DownloadWatch? _watch;
  void _heardFormats() => setState(() {});
  TvTypeHint? typeHint;
  GuestHost? guests;
  final used = {Destination.home};
  Destination selected = Destination.home;
  @override
  void dispose() {
    if (!session.api.isDisplay) const SystemShelf().stop();
    _back.dispose();
    _watch?.dispose();
    unheardFormats.removeListener(_heardFormats);
    homeScroll.dispose();
    homeShelves.dispose();
    search.dispose();
    resume.dispose();
    homeTab.dispose();
    notebookTab.dispose();
    highlightsFocus.dispose();
    watcher?.cancel();
    if (_android) _inbox.setMethodCallHandler(null);
    routes?.visit = null;
    session.readingSpot
      ..removeListener(changedSpot)
      ..removeListener(_pages.ask);
    _letters?.removeListener(_pages.ask);
    if (!session.api.isDisplay) {
      session.lastFilm.removeListener(changedSpot);
      session.filmRun.removeListener(changedSpot);
    }
    if (_offers) session.tvOffer.removeListener(changedSpot);
    _offering?.dispose();
    _turns?.dispose();
    _rooms?.dispose();
    _hub?.live.on.removeListener(called);
    _hub?.desk.writing.removeListener(wrote);
    _hub?.dispose();
    sounds?.desk.value = null;
    heardInChats.dispose();
    session.sounding
      ..removeListener(heardBook)
      ..leave();
    calling.dispose();
    places.dispose();
    _tvDock?.dispose();
    dropTvSign();
    if (_sharing?.leaving == _leaveTv) _sharing?.leaving = null;
    door.dispose();
    listening.dispose();
    typeHint?.dispose();
    guests?.dispose();
    session.dispose();
    super.dispose();
  }

  PrimaryBar nestedNavigation(BuildContext c) {
    final size = displayOf(c);
    return PrimaryBar(
      nested: true,
      leading: !size.mobile && !size.couch
          ? circle(
              c.words.settingsNavigation,
              Icons.view_sidebar_outlined,
              () => showNavigation(c, above: true),
              flat: true,
            )
          : null,
      prefs: StyleScope.of(c)?.settings.chrome ?? Personalization.defaults,
      selected: selected,
      select: selectAbove,
      searching: selected == Destination.library && search.searching,
      search: searchAbove,
      homeTab: homeTab,
      notebookTab: notebookTab,
      chats: widget.reader.canAsk,
      account: profile,
    );
  }

  MiniPlayer mini(ListeningItem item, {GlobalKey? key, double collapse = 0}) =>
      MiniPlayer(
        session,
        item,
        (frame) => item.heard
            ? playRecording(item.player, dock: key, lifted: frame)
            : read(item.book, null, null, true, null, key, frame),
        choose: (move) => switch (item.voice) {
          final voice? => held(move, item.book, key, listening: voice.r),
          null => heldRecording(move, item.player, key),
        },
        key: key,
        collapse: collapse,
      );

  void heldRecording(HeldMove move, HeardBook book, GlobalKey? dock) {
    switch (move) {
      case HeldMove.tv:
        withTv();
      case HeldMove.about:
        if (book.shelved case final shelved?) open(shelved);
      case _:
        unawaited(
          playRecording(book, dock: dock, contents: move == HeldMove.contents),
        );
    }
  }

  void held(
    HeldMove move,
    CatalogBook book,
    GlobalKey? dock, {
    ReadingSession? listening,
    ReadyChapter? ready,
  }) {
    switch (move) {
      case HeldMove.bookmark:
        unawaited(
          bookmarkPlace(
            context,
            session,
            book,
            listening: listening,
            ready: ready,
          ),
        );
      case HeldMove.about:
        open(book);
      case HeldMove.tv:
        withTv();
      case HeldMove.focus ||
          HeldMove.listen ||
          HeldMove.page ||
          HeldMove.contents:
        unawaited(read(book, null, null, false, null, dock, null, null, move));
    }
  }

  bool get inChats => selected == Destination.ask && newChatOn(context);

  ShelfPlayer? shelfPlayer(BuildContext c, {GlobalKey? key}) {
    if (_hub?.live case final live?
        when calling.value && !(inChats && hub.desk.writing.value)) {
      return CallStrip(session, live, key: key);
    }
    final prefs = StyleScope.of(c)?.settings.chrome ?? Personalization.defaults;
    if (session.filmRun.value case final run?) {
      return RunStrip(run, runDoors(run), key: key);
    }
    final rests = !session.api.isDisplay && prefs.enabled('resume');
    if (session.lastFilm.card case final film? when rests) {
      return FilmStrip(session, film, filmDoors(film), key: key);
    }
    final item = listening.visibleItem;
    final offer = displayOf(c).mobile && !session.api.isDisplay
        ? session.tvOffer
        : null;
    if (item != null) return mini(item, key: key);
    final spot =
        offer?.spot(session.readingSpot.value) ?? session.readingSpot.value;
    final d = displayOf(c);
    if (spot == null || !d.mobile) {
      return null;
    }
    if (!prefs.enabled('resume')) return null;
    return ResumeStrip(
      session,
      spot,
      (launch) => read(spot.book, null, null, false, null, key, null, launch),
      () => session.rememberReading(null),
      choose: (move) => held(move, spot.book, key, ready: spot.ready),
      play: () => unawaited(hear(spot.book)),
      listen: () => unawaited(openHeard(spot.book)),
      tv: offer?.beside(spot.book.id, withTv),
      ask:
          widget.reader.canAsk &&
              !session.offline &&
              prefs.enabled('ask', fallback: false)
          ? askFromBar
          : null,
      key: key,
    );
  }

  FilmDoors filmDoors(VideoCard film) => (
    resume: () =>
        unawaited(playFilm(context, session, film, open, rises: true)),
    open: () => unawaited(
      playFilm(context, session, film, open, rises: true, rests: true),
    ),
    page: () => unawaited(openFilm(context, session, film, open)),
    startOver: () =>
        unawaited(playFilm(context, session, film, open, beginning: true)),
    seen: () => unawaited(session.films.watched(film.work, watched: true)),
    book: listening.item == null && session.readingSpot.value == null
        ? null
        : session.lastFilm.showBook,
  );

  FilmDoors runDoors(FilmRun run) {
    final showBook = listening.item != null || session.readingSpot.value != null
        ? () {
            unawaited(run.close());
            session.lastFilm.showBook();
          }
        : null;
    return (
      resume: () => unawaited(openRun(context, session, run)),
      open: () => unawaited(openRun(context, session, run)),
      page: () {
        if (run.watching.card case final film?) {
          unawaited(openFilm(context, session, film, open));
        }
      },
      startOver: () {
        unawaited(run.watching.goTo(Duration.zero));
        unawaited(openRun(context, session, run));
      },
      seen: () => unawaited(_seen(run)),
      book: showBook,
    );
  }

  Future<void> _seen(FilmRun run) async {
    final film = run.watching.card;
    await run.close();
    if (film != null) await session.films.watched(film.work, watched: true);
  }

  void bookOpened() {
    unawaited(session.closeFilm());
    session.lastFilm.bookOpened();
  }

  void heardBook() {
    if (!session.sounding.on || calling.value || listening.item == null) return;
    bookOpened();
  }

  void _offerTv({required bool on}) {
    if (_offers == on) return;
    _offers = on;
    session.tvs.input = on;
    _offering?.dispose();
    _offering = on ? TvOffering(session, _navigator) : null;
    on
        ? session.tvOffer.addListener(changedSpot)
        : session.tvOffer.removeListener(changedSpot);
  }

  void withTv() {
    final tv = session.tvOffer.first;
    if (tv != null) showRemote(context, session, tv.id, tv.name);
  }

  bool get expandedEditor =>
      selected == Destination.notebook && inspectingNote && !highlights;

  bool get _filmBar => session.filmRun.value != null && !calling.value;

  late final sounds = SoundHost.of(context);
  late final heardInChats = StillHeard(
    session.sounding.changes,
    () => session.sounding.plays,
    watching: false,
  );

  bool get _heardBar =>
      heardInChats.value && session.filmRun.value == null && !calling.value;

  void openListening(ListeningItem item) => unawaited(
    item.heard ? playRecording(item.player) : read(item.book, null, null, true),
  );

  bool get _asksHere =>
      selected == Destination.ask &&
      session.reader.canAsk &&
      newChatOn(context);

  Widget collectionBar(BuildContext context) {
    final localDock = GlobalKey();
    return ListenableBuilder(
      listenable: shelfChanges,
      builder: (context, _) => NestedPhoneBar(
        session,
        nestedNavigation(context),
        shelfPlayer(context, key: localDock),
      ),
    );
  }

  bool _stillOpens(CatalogBook book) => switch (routes?.above.lastOrNull) {
    ModalRoute(
      isCurrent: true,
      :final animation?,
      :final offstage,
      settings: RouteSettings(
        arguments: ReaderLocation(key: 'book', :final id),
      ),
    ) =>
      id == book.id && (offstage || !animation.isCompleted),
    _ => false,
  };

  void open(CatalogBook book, [OverReader? over]) {
    if (_stillOpens(book)) return;
    final size = displayOf(context);
    final source = size.mobile ? routes?.collection : null;
    final localDock = GlobalKey();
    final page = over != null
        ? over.page(
            session,
            book,
            open: open,
            read: (book, {href, citation, listen = false}) =>
                unawaited(listen ? hear(book) : read(book, href, citation)),
          )
        : ListenableBuilder(
            listenable: shelfChanges,
            builder: (context, _) {
              return CollectionChrome(
                collectionBar,
                jacketSource: source,
                child: BookDetails(
                  session,
                  book,
                  open,
                  read,
                  listen: (book) => hear(book, localDock),
                  dock: shelfPlayer(context, key: localDock),
                  navigation: nestedNavigation,
                ),
              );
            },
          );
    final location = ReaderLocation(['book', book.id], book.title);
    if (size.mobile) {
      final staying = StayingPage(page);
      unawaited(
        Navigator.of(context).push(
          BookRoute(
            settings: RouteSettings(arguments: location),
            reduced: MediaQuery.disableAnimationsOf(context),
            from: over?.from,
            builder: (_) => staying,
          ),
        ),
      );
    } else {
      final show = size.couch ? showLinkedPage : showPage<void>;
      unawaited(show(context, page, location: location));
    }
  }

  bool atBook = false;

  Future<void> playKey() async {
    if (atBook) return;
    final parked = listening.item;
    if (parked != null) {
      return parked.player.canPause
          ? parked.player.toggle()
          : parked.heard
          ? parked.player.toggle()
          : unawaited(speak(parked.book));
    }
    final book = (await session.home).featured;
    if (book != null && mounted && !atBook) unawaited(goOn(book));
  }

  Future<void> goOn(CatalogBook book) async {
    if (book.heard?.playable ?? false) return hear(book);
    final way = await wayToGoOn(session, book);
    if (mounted && !atBook) await _resumeIn(book, way);
  }

  Future<void> readNext(CatalogBook book, ReadingWay way) =>
      book.recorded || way == ReadingWay.listen
      ? hear(book)
      : _resumeIn(book, way);

  Future<void> _resumeIn(CatalogBook book, ReadingWay way) =>
      readIn(session, book, way, () => unawaited(speak(book)));

  Future<void> speak(CatalogBook book) =>
      read(book, null, null, false, null, null, null, null, null, true);

  Future<void> catchUp(CatalogBook book) =>
      read(book, null, null, true, null, null, null, null, null, false, true);

  Future<void> hear(CatalogBook book, [GlobalKey? dock, ReaderPlace? from]) =>
      book.recording?.playable ?? false
      ? playBook(context, session, book)
      : read(
          book,
          null,
          null,
          true,
          null,
          dock,
          null,
          null,
          null,
          displayOf(context).couch,
          false,
          from,
        );

  Future<void> openHeard(CatalogBook book) =>
      playBook(context, session, book, plays: false);

  bool _beginning = false;
  Future<void> again(CatalogBook book, [ReadingWay? way]) async {
    if (_beginning || listening.saving) return;
    final recording = book.heard?.playable ?? false;
    _beginning = true;
    try {
      if (!recording && listening.item != null) {
        if (!await finishListening(context, listening) || !mounted) return;
        setState(() {});
      }
      if (!await beginAgain(context, session, book, recording: recording)) {
        return;
      }
    } finally {
      _beginning = false;
    }
    if (!mounted) return;
    if (recording) return playBook(context, session, book, again: true);
    if (way == ReadingWay.listen) return hear(book);
    if (way == null) return read(book);
    await readIn(session, book, way, () => unawaited(read(book)));
  }

  Rect? _boundsOf(GlobalKey? dock) =>
      switch ((dock ?? dockKey).currentContext?.findRenderObject()) {
        final RenderBox box when box.hasSize =>
          box.localToGlobal(Offset.zero) & box.size,
        _ => null,
      };

  late final door = HeardDoor(
    session,
    listening,
    parked: (item) {
      if (mounted) setState(() {});
      if (session.api.isDisplay) controlDocked(item);
    },
  );

  Future<void> playRecording(
    HeardBook book, {
    GlobalKey? dock,
    Rect? lifted,
    bool contents = false,
  }) async {
    if (listening.saving || door.open) return;
    bookOpened();
    final same = door.holds(book.id);
    if (listening.item != null && !same) {
      if (!await finishListening(context, listening) || !mounted) {
        return book.dispose();
      }
    }
    final from = same ? _boundsOf(dock) : null;
    final fromDetails = switch (book.shelved) {
      final shelved? => routes?.showingBook(shelved.id) ?? false,
      null => false,
    };
    final within = atBook;
    atBook = true;
    final onward = await door.show(
      context,
      book,
      from: from,
      lifted: from == null ? null : lifted,
      contents: contents,
    );
    atBook = within;
    if (!mounted) return;
    session.refresh();
    if (onward == null) return;
    if (!onward.page) return read(onward.book);
    if (!fromDetails) open(onward.book);
  }

  Future<void> read(
    CatalogBook book, [
    String? href,
    ReaderCitation? citation,
    bool listen = false,
    String? person,
    GlobalKey? sourceDock,
    Rect? lifted,
    ReadingLaunch? launch,
    HeldMove? move,
    bool speaks = false,
    bool recalls = false,
    ReaderPlace? from,
  ]) async {
    if (listening.saving) return;
    if (book.recorded) return openHeard(book);
    bookOpened();
    final parked = listening.item;
    final same =
        parked != null &&
        !parked.heard &&
        parked.book.id == book.id &&
        href == null &&
        citation == null &&
        person == null &&
        (move == null || move == HeldMove.contents);
    await door.rest();
    if (!mounted) return;
    if (parked != null && !same) {
      if (!await finishListening(context, listening) || !mounted) return;
      setState(() {});
    }
    final display = displayOf(context);
    final dockViewport = MediaQuery.sizeOf(context);
    final dockBounds = same ? _boundsOf(sourceDock) : null;
    final departing = same ? listening.take(expanding: true) : null;
    var resume = departing?.voice;
    CatalogBook? current = book;
    final within = atBook;
    while (mounted && current != null) {
      lastBook = current;
      atBook = true;
      final reading = current;
      final arrival = resume == null && current == book ? launch : null;
      final fromDetails = routes?.showingBook(reading.id) ?? false;
      var about = false, notebook = false;
      VoidCallback? next;
      current = await Navigator.of(context).push(
        ReaderRoute<CatalogBook>(
          settings: RouteSettings(
            arguments: ReaderLocation(['reader', reading.id], reading.title),
          ),
          listening: resume != null || listen || move == HeldMove.listen,
          linkedPassage: href != null && displayOf(context).mobile,
          mobile: display.mobile,
          portraitDock: display.mobile && !display.short,
          dockBounds: resume != null ? dockBounds : null,
          dockViewport: dockViewport,
          lifted: resume != null ? lifted : null,
          reading: arrival,
          expanded: resume == null || departing == null
              ? null
              : () {
                  if (mounted) setState(() => listening.expanded(departing));
                },
          reduced: MediaQuery.disableAnimationsOf(context),
          builder: (_) => ReadingPage(
            session,
            reading,
            href,
            citation: citation,
            resume: resume,
            arrival: arrival,
            minimize: (player) {
              setState(() => listening.park((book: reading, player: player)));
              if (session.api.isDisplay) {
                controlDocked((book: reading, player: player));
              }
              unawaited(
                player.r
                    .save()
                    .catchError((Object _) => false)
                    .whenComplete(session.lookAgain),
              );
            },
            startListening: listen,
            speaks: speaks,
            recalls: recalls,
            from: from,
            move: move,
            onReturn: session.rememberReading,
            person: person,
            about: () => about = true,
            notebook: display.couch ? null : () => notebook = true,
            look: (over) => open(reading, over),
            then: (run) => next = run,
          ),
        ),
      );
      atBook = within;
      resume = null;
      href = null;
      citation = null;
      listen = false;
      speaks = false;
      recalls = false;
      from = null;
      move = null;
      person = null;
      if (!mounted) return;
      if (listening.item != null) {
        final d = displayOf(context);
        if (!fromDetails || d.couch) {
          Navigator.of(context).popUntil((r) => r.isFirst);
        }
        return;
      }
      session.refresh();
      if (next case final run?) return run();
      if (notebook) {
        Navigator.of(context).popUntil((r) => r.isFirst);
        openStudyNote();
      } else if (about && !fromDetails) {
        open(reading);
      }
    }
  }

  Future<void> openOnTv(
    String id,
    ReadingWay? way, {
    required bool plays,
  }) async {
    final raw = await session.catalog.details(id);
    final book = CatalogBook.fromJson(raw['book'] as Json);
    if (!mounted ||
        book.id != id ||
        raw['canRead'] == false && !book.recorded) {
      return;
    }
    final reading = session.tv?.current;
    if (reading == null) {
      if (session.filmOnTv.value != null) await homeOnTv();
      if (!mounted) return;
      if (plays) return unawaited(hear(book));
      if (way == ReadingWay.listen && (book.recording?.playable ?? false)) {
        return unawaited(openHeard(book));
      }
      session.readFrom?.call(book, way: HeldMove.of(way));
      return;
    }
    Navigator.of(context).popUntil(
      (route) => switch (route.settings.arguments) {
        ReaderLocation(key: 'reader') => true,
        _ => route.isFirst,
      },
    );
    if (way != null) {
      session.onTv.once(id, (tv) => tv.opensIn(way, plays: plays));
    }
    await reading.openAnother?.call(book);
  }

  Future<void> homeOnTv() async {
    final reading = session.onTv.value;
    reading?.pause();
    try {
      await reading?.keepPlace();
    } on ApiFailure catch (_) {}
    if (!mounted) return;
    Navigator.of(context).popUntil((route) => route.isFirst);
    tab(Destination.home, reopen: true);
  }

  DockedOnTv? _tvDock;
  OverlayEntry? _tvSign;

  void dropTvSign() {
    if (_tvSign?.mounted ?? false) _tvSign!.remove();
    _tvSign?.dispose();
    _tvSign = null;
  }

  void controlDocked(ListeningItem item) {
    final awake = AwakeScope.of(context), player = item.player;
    final docked = _tvDock = switch (item.voice) {
      final voice? => TvDock(session, voice, () => context.words, awake),
      null => HeardDock(player, awake),
    };
    dropTvSign();
    final sign = _tvSign = OverlayEntry(
      builder: (_) => TvPlaying(session, item),
    );
    if (displayOf(context).couch) Navigator.of(context).overlay?.insert(sign);
    void left() {
      if (listening.item?.player == player) return;
      listening.removeListener(left);
      if (_tvSign == sign) dropTvSign();
      if (_tvDock != docked) return;
      _tvDock = null;
      docked.dispose();
    }

    listening.addListener(left);
  }

  void tab(Destination next, {bool reopen = false}) {
    if (selected == next && !reopen) return;
    if (widget.access.browser) links.cancel();
    routes?.root(address(next));
    if (!session.api.isDisplay) FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      if (next == Destination.library) search.visitLibrary();
      selected = next;
      used.add(next);
      places.take(placeOf(next));
      heardInChats.watching = next == Destination.ask;
    });
    session.elsewhere.turned();
  }

  Widget settings({String? initial, SettingsStart? start}) =>
      displayOf(context).couch
      ? CouchSettings(session, leave: widget.exit)
      : ReaderSettings(session, initial: initial, start: start, open: open);

  Future<void> couchSettings() => showPage<void>(context, settings());

  Widget framedSettings([SettingsStart? start]) =>
      SettingsFrame(nestedNavigation, collectionBar, settings(start: start));

  Future<void> profile() async {
    if (displayOf(context).roomy && !session.api.isDisplay) {
      if (routes?.inSettings ?? false) return;
      return showPage<void>(
        context,
        framedSettings(),
        location: PageSteps.base,
        allowSnapshotting: false,
      );
    }
    if (displayOf(context).mobile && !session.api.isDisplay) {
      return openSettingsMenu(
        context,
        settings(),
        const ReaderLocation(['settings']),
      );
    }
    if (displayOf(context).couch) {
      return openCouchAccount(
        context,
        session,
        (item) => unawaited(_couchAccount(item)),
      );
    }
    final item = await chooseAccountAction(
      context,
      widget.reader.name,
      tv: session.api.isDisplay,
    );
    if (!mounted) return;
    if (item == AccountAction.notes) {
      Navigator.of(context).popUntil((route) => route.isFirst);
      tab(Destination.notebook, reopen: true);
    } else if (item == AccountAction.inbox) {
      await openPreference<void>(
        context,
        Inbox(session, open),
        location: const ReaderLocation(['inbox']),
      );
    } else if (item == AccountAction.activity) {
      await showPage<void>(context, ActivityPage(session, open));
    } else if (item == AccountAction.settings) {
      await openSettingsMenu(
        context,
        settings(),
        const ReaderLocation(['settings']),
      );
    } else if (item != null &&
        [
          AccountAction.reading,
          AccountAction.voice,
          AccountAction.account,
        ].contains(item)) {
      await showPage<void>(
        context,
        settings(initial: item.name),
        location: const ReaderLocation(['settings']),
      );
    }
    if (item == AccountAction.exit && mounted) {
      await signOutReader(context, session, widget.exit);
    }
  }

  Future<void> _couchAccount(AccountAction item) => switch (item) {
    AccountAction.activity => showPage(context, CouchActivity(session, open)),
    AccountAction.inbox => showPage(context, CouchNews(session, open)),
    AccountAction.settings => couchSettings(),
    AccountAction.exit => signOutReader(context, session, widget.exit),
    _ => Future.value(),
  };

  CatalogBook? lastBook;

  void askFromBar(CatalogBook? selectedBook, String? spoken) async {
    if (!widget.reader.canAsk) return;
    final tabAtStart = selected;
    var book = selectedBook ?? lastBook;
    if (book == null) {
      try {
        book = (await session.home).askBook;
      } on Object catch (_) {}
    }
    if (!mounted ||
        tabAtStart != selected ||
        ModalRoute.isCurrentOf(context) == false) {
      return;
    }
    if (book == null && spoken != null) {
      selectLink(ReaderLocation(['search', spoken]));
    } else {
      unawaited(
        openChat(null, book: book, question: spoken, askNow: spoken != null),
      );
    }
  }

  NotesDoors notesDoors() => NotesDoors(
    session: session,
    visit: visitPassage,
    ask: widget.reader.canAsk
        ? (book, question, {about}) => unawaited(
            openChat(
              null,
              book: book,
              question: question,
              askNow: question != null,
              about: about,
            ),
          )
        : null,
    library: () => tab(Destination.library),
    note: openKeptNote,
    chat: (id) => unawaited(openChat(id)),
    live: widget.reader.canAsk && newChatOn(context) ? hub.live : null,
  );

  Widget page(Destination item) => switch (item) {
    Destination.series || Destination.authors => GroupIndex(
      session,
      open,
      item == Destination.series ? GroupType.series : GroupType.author,
      tab: true,
    ),
    Destination.home => SidewaysScope(
      homeShelves,
      child: DiscoveryView(
        session,
        open,
        read,
        () => tab(Destination.library),
        openStudyNote,
        (book, action) => openChat(
          null,
          book: book,
          question: action.prompt(context.words),
          askNow: true,
        ),
        scroll: displayOf(context).mobile || displayOf(context).narrow
            ? homeScroll
            : null,
        resume: displayOf(context).couch ? resume : null,
        listen: hear,
        goOn: goOn,
        passage: (mark) => unawaited(openMark(mark)),
        visit: visitPassage,
        talk: session.reader.canAsk && newChatOn(context) ? hub : null,
        listeningBook: listening.visibleItem?.book.id,
      ),
    ),
    Destination.library when displayOf(context).couch => CouchLibrary(
      session,
      open,
    ),
    Destination.library => LibraryTab(
      session,
      search,
      open: open,
      read: read,
      back: leaveSearch,
      close: () => selectLink(const ReaderLocation(['library'])),
      change: searched,
      last: lastBook,
      ask: (book, question) => openChat(
        null,
        book: book,
        question: question,
        askNow: question != null,
      ),
      visit: (book, href, quote, person) => read(
        book,
        href,
        session.api.isDisplay && href != null && quote != null
            ? ReaderCitation(book.id, href, quote)
            : null,
        false,
        person,
      ),
    ),
    Destination.ask when newChatOn(context) => ListenableBuilder(
      listenable: listening,
      builder: (context, _) => ChatStage(
        rooms,
        active: selected == Destination.ask,
        history: showingHistory,
        toggleHistory: showHistory,
        safeBottom: widget.safeBottom,
        raised: shelfPlayer(context) != null && !displayOf(context).roomy,
        talk: (back) => ChatPage(
          hub.desk,
          active: selected == Destination.ask,
          history: showingHistory,
          toggleHistory: showHistory,
          back: back,
          models: (button) => unawaited(hub.models(button)),
          film: session.filmRun.value,
          barred: true,
          playing: switch (listening.item) {
            null => null,
            final item => ListeningCapsule(session, item),
          },
          headed: _heardBar,
          safeBottom: widget.safeBottom,
        ),
      ),
    ),
    Destination.ask when displayOf(context).couch => CouchChats(
      session,
      active: selected == Destination.ask,
      onThread: rememberChat,
      key: couchChats,
    ),
    Destination.ask => AskWorkspace(
      session,
      active: selected == Destination.ask,
      history: showingHistory,
      toggleHistory: showHistory,
      onThread: rememberChat,
      open: openChat,
      activityButton: displayOf(context).narrow
          ? ActivityButton(session, openChat)
          : null,
    ),
    Destination.notebook when displayOf(context).couch => CouchNotes(
      session,
      active: selected == Destination.notebook,
      visit: visitPassage,
      key: couchNotes,
    ),
    Destination.notebook =>
      pagedNotes
          ? NotebookStage(
              notesDoors(),
              active: selected == Destination.notebook,
              older: olderNotes || highlights,
              showOlder: showOlderNotes,
              openNote: openKeptNote,
              notes: notebookViews(context),
              key: notebookStage,
            )
          : notebookViews(context),
  };

  Future<void> openMark(HomeHighlight mark) async {
    try {
      final book = await session.catalog.book(mark.bookId);
      if (!mounted) return;
      switch (mark.href) {
        case final href?:
          visitPassage(book, href, mark.quote);
        case null:
          open(book);
      }
    } on ApiFailure catch (failure) {
      if (mounted) toast(context, humanError(failure));
    }
  }

  void visitPassage(CatalogBook book, String href, String? quote) => unawaited(
    read(
      book,
      href,
      quote != null && (session.api.isDisplay || phoneWriting(context))
          ? ReaderCitation(book.id, href, quote)
          : null,
    ),
  );

  Widget notebookViews(BuildContext context) => NotebookViews(
    highlightsFocus: session.api.isDisplay ? highlightsFocus : null,
    highlights: highlights,
    create: session.api.isDisplay || notebookBusy
        ? null
        : () => notebookKey.currentState?.createNote(),
    inspect: inspectingNote && !highlights,
    switchTo: (value) {
      olderNotes = pagedNotes;
      setHighlights(value);
    },
    leave: pagedNotes ? () => showOlderNotes(false) : null,
    child: highlights
        ? HighlightView(session, openHighlight, key: highlightView)
        : NotebookPage(
            session,
            read: read,
            key: notebookKey,
            inspect: (value) {
              if (mounted && value != inspectingNote) {
                setState(() => inspectingNote = value);
              }
            },
            busy: (value) {
              if (mounted && value != notebookBusy) {
                setState(() => notebookBusy = value);
              }
            },
            library: () => tab(Destination.library),
            hasBook: lastBook != null,
            details: open,
            visit: visitPassage,
            ask: (book, question) => openChat(
              null,
              book: book,
              question: question,
              askNow: question != null,
            ),
          ),
  );

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final prefs =
        StyleScope.of(context)?.settings.chrome ?? Personalization.defaults;
    session.phoneResume = d.mobile && prefs.enabled('resume');
    final chats = widget.reader.canAsk;
    final expandedNote = expandedEditor;
    final player = shelfPlayer(context, key: dockKey);
    final pinned =
        sidebar && d.split && !d.narrow && !d.portraitTablet && !d.couch;
    final nav = pinned && d.sidePanels
        ? TabletSidebar(
            prefs: prefs,
            chats: chats,
            selected: selected,
            searching: selected == Destination.library && search.searching,
            pinned: true,
            select: selectTab,
            search: findBooks,
            account: profile,
            close: () => setState(() => sidebar = false),
          )
        : PrimaryBar(
            prefs: prefs,
            selected: selected,
            select: selectTab,
            homeTab: homeTab,
            notebookTab: notebookTab,
            chats: chats,
            leading: !d.mobile && !d.couch
                ? circle(
                    context.words.settingsNavigation,
                    Icons.view_sidebar_outlined,
                    () => showNavigation(context),
                    size: d.tabletTools ? 48 : 44,
                    flat: true,
                  )
                : null,
            sidebar: pinned,
            searching: selected == Destination.library && search.searching,
            search: findBooks,
            account: profile,
          );
    final account = AccountBadge(
      widget.reader.name,
      profile,
      unread: d.mobile ? session.attention : null,
    );
    final activity = d.mobile
        ? const SizedBox.shrink()
        : ActivityButton(session, openChat);
    final body = SaidAfresh(
      key: pageStack,
      child: IndexedStack(
        index: selected.index,
        children: [
          for (final item in Destination.values)
            TickerMode(
              enabled: item == selected,
              child: HeroMode(
                enabled: item == selected,
                child: used.contains(item)
                    ? page(item)
                    : const SizedBox.shrink(),
              ),
            ),
        ],
      ),
    );
    if (d.couch) {
      return ResumeKey(
        () {
          if (_tvDock == null) unawaited(playKey());
        },
        child: CouchShell(
          session,
          doors: [
            for (final item in CouchShell.tabs(prefs, chats: chats))
              (
                item: item,
                page: used.contains(item)
                    ? page(item)
                    : const SizedBox.shrink(),
              ),
          ],
          search: search.query == null
              ? const SizedBox.shrink()
              : CouchSearch(
                  session,
                  search,
                  open: open,
                  visit: visitPassage,
                  person: (book, name) =>
                      unawaited(read(book, null, null, false, name)),
                  ask: (question) => unawaited(
                    openChat(null, question: question, askNow: true),
                  ),
                  change: searched,
                ),
          selected: selected,
          searching: selected == Destination.library && search.searching,
          select: selectTab,
          find: findBooks,
          step: couchStep,
          profile: () => unawaited(profile()),
          settings: () => unawaited(couchSettings()),
          activity: activity,
          player: player is CallStrip ? player : null,
        ),
      );
    }
    if (d.roomy) {
      final bar = player == null
          ? null
          : StepAside(
              PlayerAside(session, player, home: selected == Destination.home),
              0,
            );
      return PopScope(
        canPop: selected == Destination.home,
        onPopInvokedWithResult: (popped, _) {
          if (!popped) back();
        },
        child: ComposerTurn(
          chats ? hub.desk.writing : null,
          (writing) => WideFrame(
            nav: nav as PrimaryBar,
            session: session,
            account: account,
            escape: stepBack,
            light: WorkspaceLight(session, selected, homeScroll),
            seat: chats && selected == Destination.ask ? WideChats.seat : null,
            composer: writing && selected == Destination.ask
                ? ListenableBuilder(
                    listenable: Listenable.merge([rooms, hub.desk, calling]),
                    builder: (context, _) => ChatDock(
                      hub.desk,
                      active: true,
                      safeBottom: 0,
                      bar: _filmBar,
                      headed: _heardBar,
                      talk: hub.talk,
                      live: hub.live,
                    ),
                  )
                : null,
            heldWidth: _asksHere ? WideColumn.talk : null,
            over: _asksHere && (_filmBar || _heardBar && !writing) ? bar : null,
            headed: _heardBar,
            field: hub.desk.height,
            held: _asksHere ? AskField(hub.desk) : bar,
            child: CollectionChrome(
              collectionBar,
              removedBook: removedBook,
              child: body,
            ),
          ),
        ),
      );
    }
    final aside = player == null
        ? null
        : PlayerAside(
            session,
            player,
            home: selected == Destination.home && d.mobile && !d.short,
          );
    final frame = WorkspaceFrame(
      homeScroll: homeScroll,
      session: session,
      safeBottom: widget.safeBottom,
      selected: selected,
      expandedNote: expandedNote,
      nav: nav,
      body: CollectionChrome(
        collectionBar,
        removedBook: removedBook,
        child: body,
      ),
      account: account,
      activity: activity,
      search: findBooks,
      searching: selected == Destination.library && search.searching,
      leaveSearch: leaveSearch,
      sidebar: pinned,
      toggleSidebar: () => setState(() => sidebar = !sidebar),
      player: player == null ? null : (fold) => StepAside(aside!, fold),
      aside: aside,
      back: back,
      chatBar: chats && newChatOn(context)
          ? (dock) => ListenableBuilder(
              listenable: Listenable.merge([rooms, hub.desk, calling]),
              builder: (context, _) => ChatDock(
                hub.desk,
                active: selected == Destination.ask,
                safeBottom: widget.safeBottom,
                dock: dock,
                bar: _filmBar,
                headed: _heardBar,
                talk: hub.talk,
                live: hub.live,
              ),
            )
          : null,
    );
    if (!d.browserTools) return frame;
    return DesktopEscape(
      dismiss: selected == Destination.library && search.searching
          ? leaveSearch
          : pinned
          ? () => setState(() => sidebar = false)
          : null,
      child: frame,
    );
  }

  bool couchStep() => switch (selected) {
    Destination.ask => couchChats.currentState?.back() ?? false,
    Destination.notebook => couchNotes.currentState?.back() ?? false,
    _ => false,
  };

  @override
  void searchFor(String words) {
    Navigator.of(context).popUntil((route) => route.isFirst);
    if (!search.searching) searchOrigin = selected;
    search.ask(words);
    tab(Destination.library, reopen: true);
  }

  void searched(String term) {
    search.edit(term);
    if (selected == Destination.library) routes?.root(address(selected));
  }

  void back() {
    if (!stepBack()) tab(Destination.home);
  }

  bool stepBack() {
    if (selected == Destination.ask && newChatOn(context)) {
      if (!showingHistory && rooms.fromList) {
        showHistory(true);
        return true;
      }
      if (showingHistory && rooms.room != null) {
        rooms.leave();
        return true;
      }
      return false;
    }
    if (selected == Destination.ask && showingHistory) {
      showHistory(false);
      return true;
    }
    if (selected == Destination.library && search.searching) {
      leaveSearch();
      return true;
    }
    if (selected == Destination.library && session.endFind?.call() == true) {
      return true;
    }
    if (selected == Destination.notebook && highlights) {
      if (highlightView.currentState?.clear() != true) {
        setHighlights(false);
      }
      return true;
    }
    if (selected == Destination.notebook) {
      final stage = notebookStage.currentState;
      if (stage?.back(onlyPages: true) == true ||
          notebookKey.currentState?.back() == true ||
          stage?.back() == true) {
        return true;
      }
    }
    return false;
  }
}
