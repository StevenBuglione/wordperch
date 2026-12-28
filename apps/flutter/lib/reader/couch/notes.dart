import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/note_facts.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/couch/standing.dart';
import '../components.dart';
import '../front/couch/search.dart' show VisitPassage;
import '../front/parts.dart' show grouped;
import '../i18n/language.dart';
import '../library_session.dart';
import '../notebook/doors.dart';
import '../notebook/shelf.dart';
import 'book_entries.dart';
import 'cards.dart';
import 'jacket.dart';
import 'note_page.dart';
import 'notebook_page.dart';
import 'panes.dart';
import 'rows.dart';
import 'shelved_notes.dart';

NotesDoors couchDoors(LibrarySession session, VisitPassage visit) =>
    NotesDoors(session: session, visit: visit, ask: null, library: () {});

Future<void> openKeptNote(
  BuildContext context,
  NotesDoors doors,
  NoteFacts note,
) => showPage<void>(
  context,
  CouchNotePage(
    doors.session,
    note,
    visit: () => doors.passage(
      note.note['bookId'] as String? ?? '',
      note.note['href'] as String? ?? '',
      note.quote,
      at: null,
    ),
  ),
);

const _recent = 'recent', _all = 'all';

class CouchNotes extends StatefulWidget {
  const CouchNotes(
    this.session, {
    required this.active,
    required this.visit,
    super.key,
  });
  final LibrarySession session;
  final bool active;
  final VisitPassage visit;

  @override
  State<CouchNotes> createState() => CouchNotesState();
}

class CouchNotesState extends State<CouchNotes> {
  late final shelf = NotesShelf(widget.session)..addListener(_changed);
  late final doors = couchDoors(widget.session, (book, href, quote) {
    widget.visit(book, href, quote);
  });
  final _panes = GlobalKey<CouchPanesState>();
  final _places = <String, FocusNode>{};
  final _entries = <String, FocusNode>{};
  Timer? _settle;
  String? _chosen;

  @override
  void initState() {
    super.initState();
    shelf.show(now: widget.active);
    if (!widget.active) unawaited(shelf.refresh());
  }

  @override
  void didUpdateWidget(CouchNotes oldWidget) {
    super.didUpdateWidget(oldWidget);
    shelf.show(now: widget.active);
    if (widget.active && !oldWidget.active) unawaited(shelf.refresh());
  }

  @override
  void dispose() {
    _settle?.cancel();
    shelf
      ..removeListener(_changed)
      ..dispose();
    for (final node in [..._places.values, ..._entries.values]) {
      node.dispose();
    }
    super.dispose();
  }

  void _changed() {
    if (mounted) setState(() {});
  }

  bool back() => _panes.currentState?.back() ?? false;

  List<ShelvedBook> get _books => shelvedBooks(shelf.home, shelf.cards.catalog);

  String get _at {
    final chosen = _chosen;
    final books = _books;
    if (chosen == _all || books.any((book) => book.key == chosen)) {
      return chosen!;
    }
    return shelf.home?.recent.isNotEmpty == true ? _recent : _all;
  }

  Future<void> show(String id) async {
    final index = shelf.cards;
    if (!index.catalog.byId.containsKey(id)) await index.load(all: true);
    final note = index.catalog.byId[id];
    if (!mounted || note == null) return;
    final book = _books
        .where((book) => book.sources.contains(note.source))
        .firstOrNull;
    _choose(book?.key ?? _all);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _entries[id]?.requestFocus();
      if (mounted) _read(note);
    });
  }

  void _read(NoteFacts note) => unawaited(openKeptNote(context, doors, note));
  void _open(String page) => unawaited(openCouchPage(context, doors, page));

  void _choose(String place) {
    setState(() => _chosen = place);
    final id = _books.where((book) => book.key == place).firstOrNull?.id;
    if (id != null) unawaited(shelf.openJournal(id));
  }

  void _look(String place, bool focused) {
    _settle?.cancel();
    if (!focused || place == _at) return;
    _settle = Timer(const Duration(milliseconds: 240), () {
      if (mounted) _choose(place);
    });
  }

  void _enter(String place) {
    _settle?.cancel();
    _choose(place);
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => _panes.currentState?.toDetail(),
    );
  }

  FocusNode _node(Map<String, FocusNode> nodes, String key) =>
      nodes.putIfAbsent(key, () => FocusNode(debugLabel: 'Notebook'));

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final cards = shelf.cards;
    if (shelf.home == null && !shelf.unread) {
      return const Center(child: CircularProgressIndicator());
    }
    if ((shelf.home?.empty ?? true) && cards.catalog.entries.isEmpty) {
      if (cards.loading) {
        return const Center(child: CircularProgressIndicator());
      }
      return shelf.unread || cards.error != null
          ? CouchRetry(words.pagesUnread, () => unawaited(shelf.refresh()))
          : CouchNote(
              words.pagesEmptyTitle,
              words.couchNoNotesHow,
              icon: Icons.bookmark_outline,
              alone: true,
            );
    }
    return CouchPanes(
      key: _panes,
      home: () => _places[_at],
      list: _list(context),
      detail: _detail(context),
    );
  }

  Widget _list(BuildContext context) {
    final words = context.words;
    final books = _books;
    final due = shelf.due;
    Widget row(
      String key,
      String title, {
      String? detail,
      String? value,
      Widget? cover,
    }) => CouchRow(
      title,
      () => _enter(key),
      detail: detail,
      picture: cover,
      value: value,
      here: _at == key,
      focusNode: _node(_places, key),
      focusChanged: (on) => _look(key, on),
    );
    return ListView(
      padding: EdgeInsets.only(
        top: CouchScroll.lead,
        bottom: CouchScroll.foot(context),
      ),
      children: [
        if (shelf.home?.recent.isNotEmpty == true)
          row(_recent, words.pagesRecent),
        if (due.isNotEmpty)
          CouchRow(
            words.pagesWorth,
            () => unawaited(
              showPage<void>(context, CouchCards(widget.session.notebook, due)),
            ),
            detail: due.length == 1
                ? words.pagesWorthOne
                : words.pagesWorthMany(due.length),
          ),
        if (shelf.cards.catalog.entries.isNotEmpty)
          row(
            _all,
            words.couchAllNotes,
            value: grouped(context, shelf.cards.catalog.entries.length),
          ),
        if (books.isNotEmpty) couchLabel(words.couchByBook),
        for (final book in books)
          row(
            book.key,
            book.title,
            detail: book.count(words),
            cover: CouchJacket(widget.session, book.id, book.title, 60),
          ),
      ],
    );
  }

  Widget _detail(BuildContext context) {
    final words = context.words;
    final at = _at;
    final catalog = shelf.cards.catalog;
    final book = _books.where((book) => book.key == at).firstOrNull;
    final id = book?.id;
    final journal = id == null ? null : shelf.journal(id);
    final lost = id != null && journal == null && shelf.lost.contains(id);
    final rows = switch (at) {
      _recent => [
        for (final card in shelf.home!.recent)
          pageRow(
            context,
            card,
            _open,
            place: _books
                .where((book) => book.id == card.book)
                .firstOrNull
                ?.title,
            node: _node(_entries, card.id),
          ),
      ],
      _all => noteEntries(
        catalog.filter(''),
        read: _read,
        node: (id) => _node(_entries, id),
        covers: widget.session,
      ),
      _ => bookEntries(
        context,
        journal: journal,
        notes: book!.notes(catalog),
        open: _open,
        read: _read,
        node: (id) => _node(_entries, id),
        write: id == null
            ? null
            : writeAbout(context, widget.session, id, book.title),
      ),
    };
    return ListView(
      key: ValueKey(at),
      padding: EdgeInsets.only(
        top: CouchScroll.lead,
        bottom: CouchScroll.foot(context),
      ),
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(
            CouchRow.inset,
            14,
            CouchRow.inset,
            20,
          ),
          child: Row(
            spacing: 32,
            children: [
              if (book != null)
                CouchJacket(widget.session, book.id, book.title, 128),
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(
                    switch (at) {
                      _recent => words.pagesRecent,
                      _all => words.couchAllNotes,
                      _ => book!.title,
                    },
                    CouchText.head,
                    bold: true,
                    tracking: -.6,
                    lines: book == null ? 1 : 2,
                  ),
                ),
              ),
            ],
          ),
        ),
        ...rows,
        if (lost)
          Padding(
            padding: const EdgeInsets.all(CouchRow.inset),
            child: text(words.pagesUnread, CouchText.body, color: muted),
          )
        else if (id != null && journal == null)
          const Padding(
            padding: EdgeInsets.all(40),
            child: Center(child: CircularProgressIndicator()),
          ),
      ],
    );
  }
}

String previewOf(NoteFacts note) => noteText(note.body).trim();

class CouchRetry extends StatelessWidget {
  const CouchRetry(this.problem, this.again, {super.key});
  final String problem;
  final VoidCallback again;

  @override
  Widget build(BuildContext context) => Center(
    child: Column(
      mainAxisSize: MainAxisSize.min,
      spacing: 28,
      children: [
        text(problem, CouchText.body, align: TextAlign.center),
        action(
          context.words.commonTryAgain,
          Icons.refresh,
          again,
          tv: true,
          first: true,
        ),
      ],
    ),
  );
}

class CouchEntry extends StatelessWidget {
  const CouchEntry({
    required this.quote,
    required this.note,
    required this.where,
    required this.run,
    this.cover,
    this.focusNode,
    super.key,
  });
  final String quote, note, where;
  final Widget? cover;
  final VoidCallback run;
  final FocusNode? focusNode;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 24),
    child: Press(
      [quote, note, where].where((part) => part.isNotEmpty).join('. '),
      run,
      Builder(
        builder: (context) => DecoratedBox(
          decoration: BoxDecoration(
            color: Standing.of(context)
                ? null
                : Tones.of(context).ink.withValues(alpha: .07),
            borderRadius: BorderRadius.circular(UiCorner.group),
          ),
          child: _words(),
        ),
      ),
      focusNode: focusNode,
      radius: UiCorner.group,
      grow: false,
    ),
  );

  Widget _words() => Padding(
    padding: const EdgeInsets.symmetric(
      horizontal: CouchRow.inset,
      vertical: 22,
    ),
    child: Row(
      spacing: 28,
      children: [
        ?cover,
        Expanded(child: _lines()),
      ],
    ),
  );

  Widget _lines() => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 10,
    children: [
      if (quote.isNotEmpty)
        text(quote, CouchText.quote, book: true, lines: 4, height: 1.36),
      if (note.isNotEmpty)
        text(
          note.replaceAll(RegExp(r'\s*\n\s*'), ' '),
          CouchText.body,
          lines: 2,
          height: 1.35,
        ),
      text(where, CouchText.small, color: muted, lines: 1),
    ],
  );
}
