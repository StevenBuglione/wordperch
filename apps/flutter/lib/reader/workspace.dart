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
import 'chat/chats.dart';
import '../data/conversations.dart';
import 'components.dart';
import 'details.dart';
import 'library_grid.dart';
import 'library_session.dart';
import 'notebook.dart';
import 'reading_page.dart';
import 'shelves.dart';

enum Destination {
  home('Home', Icons.home_rounded),
  library('Library', Icons.auto_stories_outlined),
  ask('Chats', Icons.forum_outlined),
  notebook('Notebook', Icons.edit_note_rounded);

  const Destination(this.label, this.icon);
  String title(ReaderStrings words) => switch (this) {
    Destination.home => words.appTabHome,
    Destination.library => words.appTabLibrary,
    Destination.ask => words.appTabChats,
    Destination.notebook => words.appTabNotes,
  };
  final String label;
  final IconData icon;
}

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
    () => ReaderSettings(session),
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
  void selectLink(ReaderLocation link) {
    switch (link.key) {
      case 'library':
      case 'search':
        if (link.key == 'search') {
          query = link.id ?? '';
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
    if (link.key == 'chats') {
      tab(Destination.ask, reopen: true);
      if (link.id != null) openChat(link.id);
      return;
    }
    tab(Destination.home);
    final words = context.words;
    final draft = link.parts.length > 2 ? link.parts.skip(2).join(':') : null;
    showPage<void>(
      context,
      book == null
          ? Subpage(
              words.studyAsk,
              ListView(
                padding: const EdgeInsets.all(28),
                children: [
                  text(words.studyAskOpenBook, 28, book: true),
                  gap(12),
                  text(words.studyAskOpenBookDetail, 18),
                  gap(20),
                  action(
                    words.studyGoToLibrary,
                    Icons.local_library_outlined,
                    () {
                      Navigator.pop(context);
                      tab(Destination.library);
                    },
                  ),
                ],
              ),
            )
          : BookAskPage(session, book, draft),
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
    Destination.library =>
      query == null
          ? const ReaderLocation(['library'], 'Library')
          : ReaderLocation(['search', if (query!.isNotEmpty) query!], 'Search'),
    Destination.notebook => ReaderLocation([
      highlights ? 'highlights' : 'notebook',
    ], 'Notebook'),
    Destination.ask => const ReaderLocation(['chats'], 'Chats'),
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
      if (!widget.access.browser) return;
      routes?.root(ReaderLocation.home);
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
    watcher?.cancel();
    if (_android) _inbox.setMethodCallHandler(null);
    routes?.visit = null;
    session.dispose();
    super.dispose();
  }

  void open(CatalogBook book) => showPage<void>(
    context,
    BookDetails(session, book, open, read),
    location: ReaderLocation(['book', book.id], book.title),
  );
  Future<void> read(
    CatalogBook book, [
    String? href,
    ReaderCitation? citation,
  ]) async {
    CatalogBook? current = book;
    while (mounted && current != null) {
      current = await showPage<CatalogBook>(
        context,
        ReadingPage(session, current, href, citation: citation),
        location: ReaderLocation(['reader', current.id], current.title),
      );
      href = null;
      citation = null;
      if (mounted) session.refresh();
    }
  }

  void tab(Destination next, {bool reopen = false}) {
    if (selected == next && !reopen) return;
    if (widget.access.browser) links.cancel();
    routes?.root(address(next));
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      selected = next;
      used.add(next);
    });
  }

  Future<void> profile() async {
    final item = await showPanel<String>(
      context,
      Builder(
        builder: (c) => Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            ListTile(
              leading: const Icon(Icons.person_outline),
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
              leading: const Icon(Icons.settings_outlined),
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
        ReaderSettings(session),
        location: const ReaderLocation(['settings'], 'Settings'),
      );
    }
    if (item == 'exit' && mounted) {
      await signOutReader(context, session, widget.exit);
    }
  }

  Widget page(Destination item) => switch (item) {
    Destination.home => TickerMode(
      enabled: selected == Destination.home,
      child: Stack(
        fit: StackFit.expand,
        children: [
          DiscoveryView(
            session,
            open,
            read,
            () => tab(Destination.library),
            openStudyNote,
            (book, action) => openChat(
              null,
              book: book,
              question: action.prompt,
              askNow: true,
            ),
            resume: displayOf(context).couch ? resume : null,
          ),
          if (displayOf(context).mobile || displayOf(context).narrow)
            Positioned(
              top: 6,
              right: 16,
              child: ActivityButton(session, openChat),
            ),
        ],
      ),
    ),
    Destination.library => LibraryGrid(
      session,
      open,
      read: read,
      key: ValueKey(libraryEpoch),
      autofocus: query == '',
      initialQuery: query ?? '',
      onSearch: (term) {
        query = term.isEmpty ? null : term;
        if (selected == Destination.library) routes?.root(address(selected));
      },
    ),
    Destination.ask => Chats(
      Conversations(session.api, session.reader.id),
      active: selected == Destination.ask,
      feed: session.activity,
      open: openChat,
      activityButton: displayOf(context).mobile || displayOf(context).narrow
          ? ActivityButton(session, openChat)
          : null,
    ),
    Destination.notebook => NotebookViews(
      highlights: highlights,
      switchTo: setHighlights,
      child: highlights
          ? HighlightView(session, openHighlight, key: highlightView)
          : NotebookPage(session, key: notebookKey),
    ),
  };
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tabs = Destination.values
        .where((v) => v != Destination.ask || widget.reader.canAsk)
        .toList();
    final small = d.mobile || d.narrow;
    final colors = Tones.of(context);
    final nav = Row(
      mainAxisAlignment: MainAxisAlignment.spaceEvenly,
      children: [
        for (final item in tabs)
          Padding(
            padding: EdgeInsets.symmetric(horizontal: small ? 0 : 4),
            child: Press(
              item.title(context.words),
              () => tab(item),
              AnimatedContainer(
                duration: motion(context, 210),
                curve: curve,
                padding: EdgeInsets.symmetric(
                  horizontal: small
                      ? 17
                      : d.couch
                      ? 32
                      : 19,
                  vertical: d.couch ? 16 : 11,
                ),
                decoration: pane(
                  fill: item == selected
                      ? small
                            ? colors.surface(context)
                            : colors.ink
                      : Colors.transparent,
                ),
                child: small
                    ? Icon(
                        item.icon,
                        color: item == selected ? colors.ink : colors.secondary,
                      )
                    : text(
                        item.title(context.words),
                        d.couch ? 25 : 17,
                        bold: item == selected,
                        color: item == selected ? base : muted,
                      ),
              ),
              focusNode: d.couch && item == Destination.home ? homeTab : null,
              first: d.couch && item == selected,
            ),
          ),
        if (small)
          circle(
            context.words.settingsAccount,
            Icons.account_circle_outlined,
            profile,
            flat: true,
          ),
      ],
    );
    return PopScope(
      canPop: selected == Destination.home,
      onPopInvokedWithResult: (popped, _) {
        if (popped) return;
        if (selected == Destination.notebook && highlights) {
          if (highlightView.currentState?.clear() != true) setHighlights(false);
          return;
        }
        tab(Destination.home);
      },
      child: Column(
        children: [
          if (!small)
            SizedBox(
              height: d.couch ? 102 : 78,
              child: Stack(
                alignment: Alignment.center,
                children: [
                  Center(
                    child: Row(mainAxisSize: MainAxisSize.min, children: [nav]),
                  ),
                  Positioned(
                    right: d.inset,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      spacing: 12,
                      children: [
                        ActivityButton(session, openChat),
                        circle(
                          context.words.settingsAccount,
                          Icons.account_circle_outlined,
                          profile,
                          size: d.couch ? 60 : 46,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          Expanded(
            child: IndexedStack(
              index: tabs.indexOf(selected),
              children: [
                for (final item in tabs)
                  TickerMode(
                    enabled: item == selected,
                    child: used.contains(item)
                        ? page(item)
                        : const SizedBox.shrink(),
                  ),
              ],
            ),
          ),
          if (small && !d.short)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 6),
              child: nav,
            ),
          if (d.short)
            Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 480),
                child: nav,
              ),
            ),
        ],
      ),
    );
  }
}
