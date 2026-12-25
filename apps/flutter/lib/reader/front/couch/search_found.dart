import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../domain/study_entry.dart' show withoutGaps;
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/grid.dart';
import '../../../ui/couch/keeper.dart';
import '../../../ui/couch/tile.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../search/results_model.dart';
import '../../shelves.dart';
import '../library_shelf.dart';
import '../search_start.dart';
import 'covers.dart';
import 'group_cells.dart';
import 'hold_menu.dart';
import 'look.dart';

const _edge = 72.0;

void enterFound(FocusScopeNode scope) {
  final known = scope.focusedChild;
  if (known?.context != null && known!.canRequestFocus) {
    scope.requestFocus();
  } else {
    FocusKeeper.place(scope);
  }
}

class _Pane extends StatelessWidget {
  const _Pane(this.slivers);
  final List<Widget> slivers;

  @override
  Widget build(BuildContext context) => CouchEdge(
    LogicalKeyboardKey.arrowLeft,
    child: CouchScroll([
      SliverToBoxAdapter(
        child: SizedBox(height: MediaQuery.paddingOf(context).top),
      ),
      ...slivers,
    ]),
  );
}

Widget _heading(String title, {String? why}) => SliverToBoxAdapter(
  child: CouchHeading(title, why: why, edge: _edge),
);

Widget _between() =>
    const SliverToBoxAdapter(child: SizedBox(height: CouchSize.between));

Widget _booksGrid(
  BuildContext context,
  LibrarySession session,
  List<CatalogBook> books,
  BookAction open, {
  required Object memory,
}) => SliverLayoutBuilder(
  builder: (context, box) {
    const columns = 4;
    final width = CouchGrid.cellWidth(
      box.crossAxisExtent,
      columns,
      edge: _edge,
    );
    final size = Size(width, width * 1.5);
    return CouchGrid(
      memory: memory,
      count: books.length,
      columns: columns,
      edge: _edge,
      height: CoverCell.extent(context, size.height),
      name: (i) => bookName(context, books[i], CoverWords.author),
      open: (i) => open(books[i]),
      hold: (cell, i) => showHoldMenu(cell, session, books[i], open),
      cell: (context, i) =>
          bookCell(context, session, books[i], CoverWords.author, size),
    );
  },
);

Widget _piles(
  BuildContext context,
  LibrarySession session,
  List<CollectionRef> groups,
  ValueChanged<CollectionRef> open, {
  required Object memory,
}) {
  final piles = [for (final one in groups) groupPile(context, one, open)];
  return CouchGrid(
    memory: memory,
    count: piles.length,
    columns: 3,
    edge: _edge,
    height: PileSize.extent(context),
    name: (i) => [piles[i].name, ?piles[i].standing].join(', '),
    open: (i) => piles[i].open(),
    cell: (context, i) =>
        PileCell(session, piles[i].name, piles[i].standing, piles[i].books),
  );
}

class CouchFound extends StatefulWidget {
  const CouchFound(
    this.session,
    this.open,
    this.hits,
    this.term, {
    required this.group,
    required this.person,
    required this.note,
    required this.suggest,
    this.ask,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final SearchResults hits;
  final String term;
  final ValueChanged<CollectionRef> group;
  final ValueChanged<Json> person, note;
  final ValueChanged<String> suggest;
  final VoidCallback? ask;

  @override
  State<CouchFound> createState() => _CouchFoundState();
}

class _CouchFoundState extends State<CouchFound> {
  static const _few = 8;
  bool _all = false;

  SearchResults get hits => widget.hits;

  Widget _tile(
    String title,
    String? detail,
    VoidCallback run, {
    IconData? icon,
  }) => SliverToBoxAdapter(
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: _edge - 26),
      child: CouchBand(
        child: CouchTile(title, run, detail: detail, icon: icon),
      ),
    ),
  );

  List<Widget> get _ask => switch (widget.ask) {
    final run? => [
      _tile(
        context.words.librarySearchAskAbout(widget.term),
        null,
        run,
        icon: Icons.auto_awesome_outlined,
      ),
    ],
    null => const [],
  };

  List<Widget> _none(BuildContext context) {
    final words = context.words;
    final near = hits.suggestion;
    return [
      _heading(
        words.tvSearchNoMatches(widget.term),
        why: near == null ? words.tvSearchTryShorter : null,
      ),
      if (near != null)
        SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(_edge, 0, _edge, 28),
            child: CouchBand(
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: CouchButton(
                  words.tvSearchDidYouMean(near),
                  Icons.search,
                  () => widget.suggest(near),
                ),
              ),
            ),
          ),
        ),
      ..._ask,
    ];
  }

  List<Widget> _some(BuildContext context) {
    final words = context.words;
    final promoted = hits.collectionFor(widget.term);
    final seen = <String>{};
    final books = [
      ?hits.best,
      ...hits.books,
    ].where((book) => seen.add(book.id)).toList();
    final shown = _all || books.length <= _few + 1
        ? books
        : books.take(_few).toList();
    List<CollectionRef> rest(List<CollectionRef> all) => [
      for (final one in all)
        if (one != promoted) one,
    ];
    final groups = [...rest(hits.series), ...rest(hits.authors)];
    return [
      if (promoted != null) ...[
        _heading(words.libraryBestMatch(promoted.name)),
        _piles(
          context,
          widget.session,
          [promoted],
          widget.group,
          memory: 'promoted',
        ),
        _between(),
      ],
      if (shown.isNotEmpty) ...[
        _heading(words.libraryBooks),
        _booksGrid(
          context,
          widget.session,
          shown,
          widget.open,
          memory: 'books',
        ),
        if (shown.length < books.length)
          _tile(
            words.studyShowAll(books.length),
            null,
            () => setState(() => _all = true),
            icon: Icons.expand_more,
          ),
        _between(),
      ],
      if (groups.isNotEmpty) ...[
        _heading(
          hits.authors.isEmpty
              ? words.librarySeries
              : hits.series.isEmpty
              ? words.libraryAuthors
              : '${words.librarySeries}, ${words.libraryAuthors}',
        ),
        _piles(context, widget.session, groups, widget.group, memory: 'groups'),
        _between(),
      ],
      if (hits.people.isNotEmpty) ...[
        _heading(words.libraryPeople),
        for (final one in hits.people)
          _tile(
            one['name'] as String,
            _where(words, one),
            () => widget.person(one),
            icon: one['kind'] == 'place'
                ? Icons.place_outlined
                : Icons.person_outline,
          ),
        _between(),
      ],
      if (hits.notes.isNotEmpty) ...[
        _heading(
          hits.notes.every((note) => note['kind'] == 'highlight')
              ? words.libraryInYourHighlights
              : words.librarySearchInNotes,
        ),
        for (final note in hits.notes)
          _tile(
            withoutGaps(
              note['quote'] as String? ?? note['body'] as String? ?? '',
            ).trim(),
            note['bookTitle'] as String?,
            () => widget.note(note),
            icon: Icons.edit_note_rounded,
          ),
        _between(),
      ],
      ..._ask,
    ];
  }

  static String _where(ReaderStrings words, Json one) {
    final (book, chapter) = (one['bookTitle'], one['firstChapter']);
    return switch (one['mentions'] ?? 1) {
      1 => words.librarySearchPersonOnce(book, chapter),
      final many => words.librarySearchPersonTimes(book, chapter, many),
    };
  }

  @override
  Widget build(BuildContext context) =>
      _Pane(hits.empty ? _none(context) : _some(context));
}

class CouchStart extends StatefulWidget {
  const CouchStart(this.session, this.open, this.group, {super.key});
  final LibrarySession session;
  final BookAction open;
  final ValueChanged<CollectionRef> group;

  @override
  State<CouchStart> createState() => _CouchStartState();
}

class _CouchStartState extends State<CouchStart> {
  ShelfPage? _page;
  List<CollectionRef> _tiles = const [];

  @override
  void initState() {
    super.initState();
    widget.session.addListener(_load);
    unawaited(_load());
  }

  @override
  void dispose() {
    widget.session.removeListener(_load);
    super.dispose();
  }

  Future<void> _load() async {
    final browse = widget.session.browse;
    try {
      final (page, authors, series) = await (
        widget.session.catalog.page(),
        browse.index(GroupType.author, covers: 3),
        browse.index(GroupType.series, covers: 3),
      ).wait;
      if (!mounted) return;
      setState(() {
        _page = page;
        _tiles = SearchStartState.mixed(authors, series);
      });
    } on Object catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final page = _page;
    final small = page != null && LibraryShelf.count(page) < LibraryShelf.few;
    return _Pane([
      if (page == null)
        _heading(words.tvSearchTitle, why: words.tvSearchBody)
      else if (small || _tiles.isEmpty) ...[
        _heading(words.libraryOnShelfNow),
        _booksGrid(
          context,
          widget.session,
          page.books.take(12).toList(),
          widget.open,
          memory: 'start',
        ),
      ] else ...[
        _heading(words.libraryBrowseYours),
        _piles(context, widget.session, _tiles, widget.group, memory: 'start'),
      ],
    ]);
  }
}
