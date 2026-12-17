import 'artwork.dart';
import '../ui/wp_glyph.dart';
import 'search/library_search.dart';
import '../data/browse.dart';
import '../domain/personalization.dart';
import 'destinations.dart';
import 'device_style.dart';
import 'primary_bar.dart';
import 'navigation_ask.dart';
import 'resume_strip.dart';
import 'search_groups.dart';
import 'book_ask/page.dart';
import 'i18n/language.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import '../domain/study_shortcuts.dart';
import 'intelligence/activity_button.dart';
import '../domain/ai_account.dart';
import 'highlights/view.dart';
import 'notebook_views.dart';
import '../domain/reader_citation.dart';
import '../data/api.dart';
import 'tv_link.dart';
import 'reader_exit.dart';
import 'reader_settings.dart';
import 'workspace_links.dart';
import 'activity_page.dart';
import 'inbox.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import '../data/access.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'ask.dart';
import 'chat/ask_workspace.dart';

import 'components.dart';
import 'details.dart';
import 'library_grid.dart';
import 'library_session.dart';
import 'notebook.dart';
import 'reading_page.dart';
import 'shelves.dart';

class Workspace extends StatefulWidget {
  const Workspace(
    this.access,
    this.reader,
    this.exit, {
    super.key,
    this.takePair,
    this.takeHandoff,
    this.initial = ReaderLocation.home,
  });
  final Access access;
  final ReaderIdentity reader;
  final VoidCallback exit;
  final String? Function()? takePair;
  final SignInLink? Function()? takeHandoff;
  final ReaderLocation initial;
  @override
  State<Workspace> createState() => _Workspace();
}

class _Workspace extends State<Workspace> {
  late final session = LibrarySession(widget.access, widget.reader);
  Timer? watcher;
  static const _inbox = MethodChannel('wordperch/inbox');
  bool get _android =>
      !widget.access.browser &&
      !session.api.isDisplay &&
      defaultTargetPlatform == TargetPlatform.android;
  Future<void> takeInbox() async {
    try {
      final open = await _inbox.invokeMethod<bool>('take');
      if (open == true && mounted) {
        await links.visit(const ReaderLocation(['inbox'], 'Inbox'));
      }
    } on MissingPluginException {
      /* No Android notification host. */
    }
  }

  ReaderNavigation? routes;
  late final links = WorkspaceLinks(
    context,
    session,
    open,
    read,
    selectLink,
    askLink,
    settings,
  );
  String? query;
  bool highlights = false;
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
  bool inspectingNote = false;
  final notebookKey = GlobalKey<NotebookPageState>();
  void openStudyNote({bool due = false, SavedTarget? saved}) {
    setHighlights(false);
    tab(Destination.notebook);
    if (!due && saved == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && selected == Destination.notebook && !highlights) {
        notebookKey.currentState?.shortcut(due: due, saved: saved);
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

  int libraryEpoch = 0;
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

  bool fromHome = false;
  bool browsed = false;

  void leaveSearch() {
    if (!fromHome) {
      selectLink(const ReaderLocation(['library'], 'Library'));
      return;
    }
    query = null;
    fromHome = false;
    tab(Destination.home);
  }

  void selectLink(ReaderLocation link) {
    switch (link.key) {
      case 'authors':
      case 'series':
        tab(Destination.byId(link.key), reopen: true);
      case 'library':
      case 'search':
        if (link.key == 'search' || query != null) {
          if (query == null) fromHome = selected == Destination.home;
          query = link.key == 'search' ? link.id ?? '' : null;
          libraryEpoch++;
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
      if (showingHistory && link.id != null) openChat(link.id);
      return;
    }
    tab(Destination.home);
    final draft = link.parts.length > 2 ? link.parts.skip(2).join(':') : null;
    showPage<void>(
      context,
      BookAskPage(session, book, draft),
      location: link.public,
    );
  }

  Future<void> openChat(
    String? id, {
    CatalogBook? book,
    String? question,
    bool askNow = false,
  }) async {
    if (!widget.reader.canAsk) return;
    await showPage<void>(
      context,
      Scaffold(
        body: SafeArea(
          child: AskPage(
            session,
            thread: id,
            book: book,
            question: question,
            askNow: askNow,
            header: true,
            onThread: (saved) =>
                routes?.current(ReaderLocation(['chats', saved], 'Chats')),
          ),
        ),
      ),
      location: id == null
          ? ReaderLocation(['ask', ?book?.id], 'Ask')
          : ReaderLocation(['chats', id], 'Chats'),
    );
  }

  ReaderLocation address(Destination value) => switch (value) {
    Destination.home => ReaderLocation.home,
    Destination.series || Destination.authors => ReaderLocation([
      value.id,
    ], value.title(context.words)),
    Destination.library =>
      query == null
          ? const ReaderLocation(['library'], 'Library')
          : ReaderLocation(['search', if (query!.isNotEmpty) query!], 'Search'),
    Destination.notebook => ReaderLocation([
      highlights ? 'highlights' : 'notebook',
    ], 'Notebook'),
    Destination.ask =>
      showingHistory
          ? const ReaderLocation(['chats'], 'Chats')
          : activeChat == null
          ? const ReaderLocation(['ask'], 'Ask')
          : ReaderLocation(['chats', activeChat!], 'Ask'),
  };

  @override
  void initState() {
    super.initState();
    if (!session.api.isDisplay) unawaited(session.alerts.start());
    session.resumePending((message) {
      if (mounted) toast(context, message);
    });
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
      if (handoff != null && widget.reader.canAsk) {
        links.visit(
          const ReaderLocation(['settings', 'intelligence']),
          handoff: handoff,
        );
      } else if (scan != null) {
        links.visit(const ReaderLocation(['settings', 'devices']), scan: scan);
      } else if (widget.initial.key != 'home') {
        links.visit(widget.initial);
      }
    });
    if (widget.access.api.isDisplay) {
      session.tv = TvLink(session.api, (id) async {
        final raw = await session.catalog.details(id);
        final book = CatalogBook.fromJson(raw['book'] as Json);
        if (!mounted || book.id != id || raw['canRead'] == false) return;
        final current = session.tv?.current;
        if (current == null) {
          unawaited(read(book));
        } else if (session.tv?.visible?.call() == true) {
          await current.openAnother?.call(book);
        }
      })..start();
      watcher = Timer.periodic(const Duration(minutes: 1), (_) async {
        try {
          final current = await widget.access.restore();
          if (mounted && current?.id != widget.reader.id) widget.exit();
        } catch (_) {
          /* A transient outage leaves the session intact. */
        }
      });
    }
  }

  final used = {Destination.home};
  var selected = Destination.home;
  @override
  void dispose() {
    resume.dispose();
    homeTab.dispose();
    notebookTab.dispose();
    highlightsFocus.dispose();
    watcher?.cancel();
    if (_android) _inbox.setMethodCallHandler(null);
    routes?.visit = null;
    session.dispose();
    super.dispose();
  }

  void open(CatalogBook book) => showPage<void>(
    context,
    BookDetails(
      session,
      book,
      open,
      read,
      listen: (book) => read(book, null, null, true),
    ),
    location: ReaderLocation(['book', book.id], book.title),
  );
  Future<void> read(
    CatalogBook book, [
    String? href,
    ReaderCitation? citation,
    bool listen = false,
    String? person,
  ]) async {
    CatalogBook? current = book;
    while (mounted && current != null) {
      lastBook = current;
      final reading = current;
      final fromDetails = routes?.showingBook(reading.id) ?? false;
      var about = false, notebook = false;
      current = await showPage<CatalogBook>(
        context,
        ReadingPage(
          session,
          current,
          href,
          citation: citation,
          startListening: listen,
          person: person,
          about: () => about = true,
          notebook: () => notebook = true,
        ),
        location: ReaderLocation(['reader', current.id], current.title),
      );
      href = null;
      citation = null;
      listen = false;
      person = null;
      if (!mounted) return;
      session.refresh();
      if (notebook) {
        Navigator.of(context).popUntil((r) => r.isFirst);
        openStudyNote();
      } else if (about && !fromDetails) {
        open(reading);
      }
    }
  }

  void tab(Destination next, {bool reopen = false}) {
    if (selected == next && !reopen) return;
    if (widget.access.browser) links.cancel();
    routes?.root(address(next));
    if (!session.api.isDisplay) FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      if (selected != next) resumeHidden = false;
      if (next == Destination.library && query == null) browsed = true;
      selected = next;
      used.add(next);
    });
  }

  Widget settings() => ReaderSettings(
    session,
    open: open,
    notebook: () {
      Navigator.of(context).popUntil((route) => route.isFirst);
      tab(Destination.notebook, reopen: true);
    },
    header: Builder(
      builder: (context) {
        final prefs =
            StyleScope.of(context)?.settings.chrome ?? Personalization.defaults;
        final chats = widget.reader.canAsk;
        void leave() =>
            Navigator.of(context).popUntil((route) => route.isFirst);
        return Padding(
          padding: const EdgeInsets.symmetric(horizontal: 24),
          child: Row(
            children: [
              if (MediaQuery.sizeOf(context).width >= 860)
                const SizedBox(width: 96),
              Expanded(
                child: Center(
                  child: PrimaryBar(
                    prefs: prefs,
                    selected: null,
                    select: (next) {
                      leave();
                      tab(next, reopen: true);
                    },
                    homeTab: homeTab,
                    notebookTab: notebookTab,
                    chats: chats,
                    ask: chats && prefs.enabled('ask')
                        ? NavigationAsk((book, spoken) {
                            leave();
                            askFromBar(book, spoken);
                          })
                        : null,
                  ),
                ),
              ),
              circle(
                context.words.appTabInbox,
                Icons.notifications_none_rounded,
                () => showPage<void>(
                  context,
                  Inbox(session, open),
                  location: const ReaderLocation(['inbox'], 'Inbox'),
                ),
              ),
              const SizedBox(width: 8),
              AccountBadge(widget.reader.name, profile),
            ],
          ),
        );
      },
    ),
  );

  Future<void> profile() async {
    final item = await showPanel<String>(
      context,
      Builder(
        builder: (c) => Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            ListTile(
              leading: const WpGlyph(Icons.person_outline),
              title: Text(widget.reader.name),
              subtitle: Text(context.words.clientReadingAccount),
            ),
            const Divider(),
            ListTile(
              leading: const Icon(Icons.inbox_outlined),
              title: Text(context.words.appTabInbox),
              onTap: () => Navigator.pop(c, 'inbox'),
            ),
            ListTile(
              leading: const Icon(Icons.insights),
              title: Text(context.words.clientReadingActivity),
              onTap: () => Navigator.pop(c, 'activity'),
            ),
            ListTile(
              leading: const WpGlyph(Icons.settings_outlined),
              title: Text(context.words.settingsTitle),
              onTap: () => Navigator.pop(c, 'settings'),
            ),
            ListTile(
              leading: const Icon(Icons.logout),
              title: Text(
                widget.access.api.isDisplay
                    ? context.words.clientDisconnectTV
                    : context.words.settingsSignOut,
              ),
              onTap: () => Navigator.pop(c, 'exit'),
            ),
          ],
        ),
      ),
    );
    if (!mounted) return;
    if (item == 'inbox') {
      await showPage<void>(
        context,
        Inbox(session, open),
        location: const ReaderLocation(['inbox'], 'Inbox'),
      );
    } else if (item == 'activity') {
      await showPage<void>(context, ActivityPage(session, open));
    } else if (item == 'settings') {
      await showPage<void>(
        context,
        settings(),
        location: const ReaderLocation(['settings'], 'Settings'),
      );
    }
    if (item == 'exit' && mounted) {
      await signOutReader(context, session, widget.exit);
    }
  }

  bool scrolled = false, resumeHidden = false;
  CatalogBook? lastBook;

  void askFromBar(CatalogBook? selectedBook, String? spoken) async {
    if (!widget.reader.canAsk) return;
    final tabAtStart = selected;
    var book = selectedBook ?? lastBook;
    if (book == null) {
      try {
        book = (await session.home).askBook;
      } catch (_) {
        /* A general chat remains available. */
      }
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

  Widget page(Destination item) => switch (item) {
    Destination.series || Destination.authors => GroupIndex(
      session,
      open,
      item == Destination.series ? GroupType.series : GroupType.author,
      tab: true,
    ),
    Destination.home => NotificationListener<ScrollNotification>(
      onNotification: (event) {
        if (event.depth == 0 &&
            event.metrics.axis == Axis.vertical &&
            selected == Destination.home) {
          final next = event.metrics.pixels > 438;
          if (next != scrolled) {
            setState(() {
              scrolled = next;
              resumeHidden = false;
            });
          }
        }
        return false;
      },
      child: DiscoveryView(
        session,
        open,
        read,
        () => tab(Destination.library),
        openStudyNote,
        (book, action) =>
            openChat(null, book: book, question: action.prompt, askNow: true),
        resume: displayOf(context).couch ? resume : null,
      ),
    ),
    Destination.library => IndexedStack(
      index: query == null ? 0 : 1,
      children: [
        // Retain the selected shelf, order and scroll offset under Search.
        // A direct search link need not fetch a second catalogue.
        if (browsed || query == null)
          ExcludeFocus(
            excluding: query != null,
            child: TickerMode(
              enabled: query == null,
              child: LibraryGrid(
                session,
                open,
                read: read,
                search: () => selectLink(ReaderLocation(['search'])),
              ),
            ),
          )
        else
          const SizedBox.shrink(),
        if (query != null)
          LibrarySearch(
            session,
            open,
            key: ValueKey(libraryEpoch),
            initial: query!,
            back: leaveSearch,
            close: () => selectLink(ReaderLocation(['library'])),
            change: (term) {
              query = term;
              if (selected == Destination.library) {
                routes?.root(address(selected));
              }
            },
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
      ],
    ),
    Destination.ask => AskWorkspace(
      session,
      active: selected == Destination.ask,
      history: showingHistory,
      toggleHistory: showHistory,
      onThread: rememberChat,
      open: openChat,
      activityButton: displayOf(context).mobile || displayOf(context).narrow
          ? ActivityButton(session, openChat)
          : null,
    ),
    Destination.notebook => NotebookViews(
      highlightsFocus: session.api.isDisplay ? highlightsFocus : null,
      highlights: highlights,
      inspect: inspectingNote && !highlights,
      switchTo: setHighlights,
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
              library: () => tab(Destination.library),
              hasBook: lastBook != null,
              details: open,
              visit: (book, href, quote) => read(
                book,
                href,
                session.api.isDisplay && quote != null
                    ? ReaderCitation(book.id, href, quote)
                    : null,
              ),
              ask: (book, question) => openChat(
                null,
                book: book,
                question: question,
                askNow: question != null,
              ),
            ),
    ),
  };
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final prefs =
        StyleScope.of(context)?.settings.chrome ?? Personalization.defaults;
    final chats = widget.reader.canAsk;
    final expandedNote =
        selected == Destination.notebook && inspectingNote && !highlights;
    final showResume =
        d.mobile &&
        !d.short &&
        !resumeHidden &&
        prefs.enabled('resume', fallback: false) &&
        (selected == Destination.library && query == null ||
            selected == Destination.home && scrolled);
    final nav = PrimaryBar(
      prefs: prefs,
      selected: selected,
      select: (next) {
        if (next == Destination.library && selected == next && query != null) {
          selectLink(const ReaderLocation(['library'], 'Library'));
        } else {
          tab(next);
        }
      },
      homeTab: homeTab,
      notebookTab: notebookTab,
      chats: chats,
      ask: !d.mobile && selected == Destination.home
          ? circle(
              context.words.appTabSearch,
              Icons.search,
              () => selectLink(const ReaderLocation(['search'])),
              size: d.couch ? 62 : 44,
              flat: true,
            )
          : null,
      resume: showResume
          ? ResumeStrip(
              session,
              read,
              askFromBar,
              ask: chats && prefs.enabled('ask'),
              dismiss: () => setState(() => resumeHidden = true),
            )
          : null,
    );
    final account = AccountBadge(widget.reader.name, profile);
    final activity = ActivityButton(session, openChat);
    final body = IndexedStack(
      key: pageStack,
      index: selected.index,
      children: [
        for (final item in Destination.values)
          TickerMode(
            enabled: item == selected,
            child: used.contains(item) ? page(item) : const SizedBox.shrink(),
          ),
      ],
    );
    final controls = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: d.couch ? 16 : 8,
      children: [
        activity,
        if (d.mobile)
          circle(
            context.words.appTabSearch,
            Icons.search,
            () => selectLink(const ReaderLocation(['search'])),
          ),
        account,
      ],
    );
    final phone = Stack(
      fit: StackFit.expand,
      children: [
        body,
        if (selected == Destination.home && !scrolled) ...[
          if (!d.short)
            Positioned(top: 8, right: 16, child: controls)
          else
            Positioned(
              top: 8,
              right: 8,
              child: Column(
                spacing: 8,
                children: [
                  account,
                  activity,
                  circle(
                    context.words.appTabSearch,
                    Icons.search,
                    () => selectLink(const ReaderLocation(['search'])),
                  ),
                ],
              ),
            ),
        ],
      ],
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        if (selected == Destination.home ||
            selected == Destination.ask ||
            selected == Destination.notebook ||
            selected == Destination.library)
          Positioned.fill(
            child: IgnorePointer(
              child: ListenableBuilder(
                listenable: session,
                builder: (_, _) => FutureBuilder(
                  future: session.home,
                  builder: (_, snapshot) => BookLight(
                    session,
                    snapshot.data?.featured,
                    const SizedBox.expand(),
                    dim: selected == Destination.home
                        ? .32
                        : selected == Destination.ask
                        ? .55
                        : .78,
                  ),
                ),
              ),
            ),
          ),
        PopScope(
          canPop: selected == Destination.home,
          onPopInvokedWithResult: (popped, _) {
            if (popped) return;
            if (selected == Destination.ask && showingHistory) {
              showHistory(false);
              return;
            }
            if (selected == Destination.library && query != null) {
              leaveSearch();
              return;
            }
            if (selected == Destination.notebook && highlights) {
              if (highlightView.currentState?.clear() != true) {
                setHighlights(false);
              }
              return;
            }
            if (selected == Destination.notebook &&
                notebookKey.currentState?.back() == true) {
              return;
            }
            tab(Destination.home);
          },
          child: d.short
              ? Row(
                  children: [
                    if (!expandedNote) ...[gap(6), nav],
                    Expanded(child: phone),
                  ],
                )
              : Column(
                  children: [
                    if (!d.mobile && !expandedNote)
                      SizedBox(
                        height: d.couch ? 102 : 78,
                        child: LayoutBuilder(
                          builder: (context, box) {
                            final wide = d.w >= 960;
                            final room = d.couch
                                ? 320.0
                                : wide
                                ? 108.0
                                : (d.w < 720 ? 64.0 : 108.0);
                            return Padding(
                              padding: EdgeInsets.symmetric(
                                horizontal: d.couch
                                    ? 64
                                    : wide
                                    ? 36
                                    : 16,
                              ),
                              child: Row(
                                children: [
                                  if (wide) gap(room),
                                  Expanded(
                                    child: Align(
                                      alignment: wide
                                          ? Alignment.center
                                          : Alignment.centerLeft,
                                      child: nav,
                                    ),
                                  ),
                                  SizedBox(
                                    width: room,
                                    child: Align(
                                      alignment: Alignment.centerRight,
                                      child: FittedBox(
                                        fit: BoxFit.scaleDown,
                                        child: controls,
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                            );
                          },
                        ),
                      ),
                    Expanded(child: d.mobile ? phone : body),
                    if (d.mobile && !expandedNote) nav,
                  ],
                ),
        ),
      ],
    );
  }
}
