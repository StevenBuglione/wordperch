import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/arrival.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/eased_text.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/top_row.dart';
import '../../ui/wp_glyph.dart';
import '../collection_chrome.dart';
import '../collection_page.dart';
import '../collections/shelf_index.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_grid.dart';
import '../library_notice.dart';
import '../library_session.dart';
import '../library_shelf_page.dart';
import '../looks_again.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../rereads.dart';
import '../search/find_page.dart';
import '../search/library_find.dart';
import '../search_groups.dart';
import '../shelves.dart';
import '../watch/phone_rows.dart';
import '../wide/library.dart';
import '../wide/parts.dart';
import '../wide/room.dart';
import 'book_shelf.dart';
import 'empty_shelf.dart';
import 'library_sections.dart';
import 'library_shelf.dart';
import 'library_waiting.dart';
import 'parts.dart';

class FrontLibrary extends StatefulWidget {
  const FrontLibrary(
    this.session,
    this.open, {
    this.read,
    this.above,
    this.add,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final BookAction? read;
  final Widget? above;
  final VoidCallback? add;

  @override
  State<FrontLibrary> createState() => _FrontLibraryState();
}

class _FrontLibraryState extends State<FrontLibrary>
    with Rereads<FrontLibrary> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() {
    unawaited(_load());
    _find.refresh();
  }

  String sort = 'added', shown = 'added';
  bool listed = false;
  LibraryShelf? shelf;
  Object? problem;
  int request = 0;
  final _scroll = ScrollController();
  late final _find = LibraryFind(widget.session, list: _scroll);

  @override
  void initState() {
    super.initState();
    widget.session.endFind = _find.end;
    unawaited(_load());
  }

  @override
  void dispose() {
    if (widget.session.endFind == _find.end) widget.session.endFind = null;
    _find.dispose();
    _scroll.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final current = ++request, order = sort;
    try {
      final found = await LibraryShelf.load(
        widget.session,
        order,
        early: (found) {
          if (!mounted || current != request || shelf != null) return;
          setState(() => _show(found, order));
        },
      );
      if (!mounted || current != request) return;
      setState(() => _show(found, order));
    } on Object catch (error) {
      if (!mounted || current != request) return;
      setState(() => problem = error);
    }
  }

  void _show(LibraryShelf found, String order) {
    problem = null;
    final known = shelf;
    final shrinks =
        known != null &&
        known.away == null &&
        !known.partial &&
        order == shown &&
        found.arriving != null &&
        found.total < known.total;
    shelf = shrinks ? known.waitingFor(found.arriving) : found;
    shown = order;
  }

  Future<void> _look() async {
    final known = shelf;
    if (known == null || known.away != null) return _load();
    final ShelfPage page;
    try {
      page = await widget.session.catalog.page(sort: sort);
    } on Object catch (_) {
      return;
    }
    if (!mounted || shelf != known) return;
    if (page.arriving == null || LibraryShelf.count(page) > known.total) {
      return _load();
    }
    setState(() => shelf = known.waitingFor(page.arriving));
  }

  Arrival? get _arriving => switch (shelf) {
    LibraryShelf(:final arriving?) => arriving,
    LibraryShelf(:final away?) => _silence(away),
    null => _silence(problem),
    _ => null,
  };

  static Arrival? _silence(Object? problem) =>
      problem is ApiFailure && problem.libraryAway ? Arrival.slow : null;

  void _arrange(String choice) {
    switch (choice) {
      case 'covers' || 'list':
        setState(() => listed = choice == 'list');
      case 'shelves':
        _browse('shelves');
      case _ when choice != sort:
        setState(() => sort = choice);
        unawaited(_load());
    }
  }

  void _browse(String shelf) => unawaited(
    showLibraryShelf(
      context,
      widget.session,
      widget.open,
      shelf,
      read: widget.read,
    ),
  );

  void _all(GroupType type) => unawaited(
    showPage<void>(
      context,
      CollectionDock.browse(
        context,
        GroupIndex(widget.session, widget.open, type),
      ),
      location: type == GroupType.author
          ? const ReaderLocation(['authors'], 'Authors')
          : const ReaderLocation(['series'], 'Series'),
    ),
  );

  void _group(CollectionRef one) => unawaited(
    showGroup(context, widget.session, widget.open, one.type, one.id),
  );

  List<Widget> _named(LibraryShelf shelf) => [
    if (shelf.collections.isNotEmpty) ...[
      gap(40),
      _Collections(widget.session, widget.open, shelf, _browse),
    ],
  ];

  List<Widget> _books(LibraryShelf shelf, BookAction open) => [
    if (listed)
      for (final (i, book) in shelf.newest.indexed)
        ShelfRow(widget.session, book, open, last: i == shelf.newest.length - 1)
    else
      Builder(
        builder: (context) => ShelfGrid(
          widget.session,
          shelf.newest,
          open,
          named: shelf.isSmall,
          across: displayOf(context).abreast
              ? WideLibrary.across(context, pageRoom(context))
              : shelf.isSmall
              ? 2
              : 3,
        ),
      ),
  ];

  List<Widget> get _above => [
    gap(10),
    if (widget.above case final card?) ...[card, gap(12)],
  ];

  List<Widget> _away(LibraryShelf shelf, Object problem) => [
    ..._above,
    Notice(humanError(problem), retry: _load),
    gap(28),
    FrontHeading(
      displayOf(context).roomy
          ? context.words.wideLibraryOnThisPhone
          : context.words.libraryOnThisPhone,
    ),
    ..._books(shelf, widget.read ?? widget.open),
  ];

  List<Widget> _sections(LibraryShelf shelf) {
    final words = context.words;
    if (shelf.total == 0) {
      return [
        if (widget.above == null)
          EmptyShelf(widget.session, add: widget.add, arriving: shelf.arriving)
        else
          ..._above,
        if (widget.above != null)
          if (shelf.arriving case final late?) LateLine(late),
      ];
    }
    if (shelf.away case final problem?) return _away(shelf, problem);
    final count = grouped(context, shelf.total);
    return [
      ..._above,
      if (shelf.arriving case final late?) LateLine(late),
      if (!shelf.isSmall) ...[
        if (shelf.partial)
          const LibraryWaiting()
        else
          ShelfTiles(widget.session, shelf.tiles, _browse),
        if (shelf.series.isNotEmpty) ...[
          gap(42),
          SeriesPiles(
            widget.session,
            shelf.series,
            _group,
            () => _all(GroupType.series),
          ),
        ],
        ..._named(shelf),
        if (!widget.session.offline) PhoneFilms(widget.session, widget.open),
        if (shelf.authors.isNotEmpty) ...[
          gap(40),
          FrontHeading(
            words.libraryAuthors,
            open: () => _all(GroupType.author),
          ),
          for (final (i, one) in shelf.authors.indexed)
            NameRow(
              widget.session,
              one.name,
              one.count,
              one.covers,
              () => _group(one),
              written: true,
              last: i == shelf.authors.length - 1,
            ),
        ],
        gap(40),
        FrontHeading(
          words.libraryAllBooksCount(shelf.total, count),
          why: switch (sort) {
            'title' => words.librarySortBy(words.librarySortTitle),
            'author' => words.librarySortBy(words.librarySortAuthor),
            _ => words.libraryNewestFirst,
          },
          open: () => _browse('all'),
        ),
      ] else
        gap(8),
      ..._books(shelf, widget.open),
      if (shelf.isSmall) ...[
        ..._named(shelf),
        if (!widget.session.offline) PhoneFilms(widget.session, widget.open),
      ],
      if (shelf.syncing case final progress?)
        Padding(
          padding: const EdgeInsets.fromLTRB(UiEdge.page, 24, UiEdge.page, 0),
          child: text(
            words.librarySyncing(progress['done'] ?? 0, progress['total'] ?? 0),
            PhoneText.note.size,
            color: quiet(context),
          ),
        ),
    ];
  }

  Widget _wide(LibraryShelf shelf) {
    final words = context.words;
    return LibraryGrid.framed(
      widget.session,
      widget.open,
      read: widget.read,
      seed: shelf.first,
      key: const ValueKey('framed library'),
      frame: (grid) => WideLibrary(
        widget.session,
        grid,
        widget.open,
        above: widget.above,
        note: _noted(shelf),
        listed: listed,
        toolRoom: widget.add == null ? 44 : 92,
        tools: _tools(
          context,
          add: widget.add,
          sort: _Arrange(
            grid.sort,
            (choice) => switch (choice) {
              'covers' || 'list' => _arrange(choice),
              _ => grid.turn(sort: choice),
            },
            listed: listed,
            collections: false,
          ),
        )!,
        doors: [
          if (!menuOpen(context)) ...[
            if (shelf.series.isNotEmpty)
              (
                name: words.librarySeries,
                icon: Icons.auto_awesome_motion_outlined,
                open: () => _all(GroupType.series),
              ),
            if (shelf.authors.isNotEmpty)
              (
                name: words.libraryAuthors,
                icon: Icons.history_edu_outlined,
                open: () => _all(GroupType.author),
              ),
          ],
          (
            name: words.libraryCollections,
            icon: Icons.collections_bookmark_outlined,
            open: () => _browse(
              shelf.collections.isNotEmpty &&
                      shelf.collections.every((row) => row.list)
                  ? 'lists'
                  : 'shelves',
            ),
          ),
        ],
      ),
    );
  }

  Widget? _noted(LibraryShelf shelf) => switch (shelf) {
    LibraryShelf(:final syncing?) => text(
      context.words.librarySyncing(syncing['done'] ?? 0, syncing['total'] ?? 0),
      PhoneText.note.size,
      color: quiet(context),
    ),
    LibraryShelf(:final arriving?) => LateLine(arriving),
    _ => null,
  };

  @override
  Widget build(BuildContext context) {
    final found = shelf;
    final whole = found != null && found.total > 0 && found.away == null;
    final body = switch (found) {
      final shelf? => _sections(shelf),
      null when _arriving != null => [
        EmptyShelf(widget.session, arriving: _arriving),
      ],
      null when problem != null => [
        Padding(
          padding: const EdgeInsets.only(top: 140),
          child: Notice(humanError(problem!), retry: _load),
        ),
      ],
      null => [
        gap(10),
        if (WideLibrary.fits(context))
          const WideLibraryWaiting()
        else if (displayOf(context).abreast)
          const WideRow(LibraryWaiting())
        else
          const LibraryWaiting(),
        gap(28),
        LateWords(
          Center(
            child: text(
              context.words.libraryLoadingBooks,
              PhoneText.second.size,
              color: quiet(context),
              tracking: -.2,
            ),
          ),
        ),
      ],
    };
    return LooksAgain(
      arriving: widget.session.offline ? null : _arriving,
      shown: found?.total,
      look: _look,
      child:
          whole &&
              !found.isSmall &&
              found.first != null &&
              WideLibrary.fits(context)
          ? _wide(found)
          : _page(body, found, whole: whole),
    );
  }

  Widget _page(List<Widget> body, LibraryShelf? found, {required bool whole}) {
    return ReachTop(
      heading: _LibraryTop(
        add: whole || widget.above != null ? widget.add : null,
        sort: whole
            ? _Arrange(
                sort,
                _arrange,
                listed: listed,
                collections: found!.collections.isEmpty,
              )
            : null,
      ),
      (context, status) => EasedText(
        FindPage(
          widget.session,
          _find,
          widget.open,
          key: const PageStorageKey('front-library'),
          hint: (found?.total ?? 0) == 0
              ? null
              : context.words.librarySearchYourLibrary,
          clip: Clip.none,
          top: SizedBox(height: status),
          bottom: SizedBox(height: PhoneChrome.clearanceOf(context) + 24),
          slivers: [
            SliverList.list(
              children: (found?.total ?? 0) == 0
                  ? body
                  : [for (final part in body) WideRow(part)],
            ),
          ],
        ),
      ),
    );
  }
}

class _Collections extends StatelessWidget {
  const _Collections(this.session, this.open, this.shelf, this.browse);
  final LibrarySession session;
  final BookAction open;
  final LibraryShelf shelf;
  final ValueChanged<String> browse;

  @override
  Widget build(BuildContext context) {
    final rows = shelf.collections;
    return Column(
      children: [
        FrontHeading(
          context.words.libraryCollections,
          open: () =>
              browse(rows.every((row) => row.list) ? 'lists' : 'shelves'),
        ),
        for (final (i, row) in rows.indexed)
          NameRow(
            session,
            row.name,
            row.count,
            row.books,
            () => openShelf(
              context,
              session,
              open,
              row.id,
              row.name,
              list: row.list,
            ),
            last: i == rows.length - 1,
          ),
      ],
    );
  }
}

class _LibraryTop extends StatelessWidget {
  const _LibraryTop({this.sort, this.add});
  final Widget? sort;
  final VoidCallback? add;

  @override
  Widget build(BuildContext context) => displayOf(context).abreast
      ? WideTitle(
          context.words.libraryLibrary,
          tools: [?_tools(context, sort: sort, add: add)],
        )
      : Padding(
          padding: const EdgeInsets.fromLTRB(20, 6, 18, 3),
          child: TopRow(
            context.words.libraryLibrary,
            trailing: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 10,
              children: [
                ?_tools(context, sort: sort, add: add),
                ?PhoneChrome.accountOf(context),
              ],
            ),
          ),
        );
}

Widget? _tools(BuildContext context, {Widget? sort, VoidCallback? add}) =>
    sort == null && add == null
    ? null
    : GlassSurface(
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (add case final run?)
              circle(context.words.libraryAddBooks, Icons.add, run, flat: true),
            ?sort,
          ],
        ),
      );

class _Arrange extends StatelessWidget {
  const _Arrange(
    this.sort,
    this.choose, {
    required this.listed,
    required this.collections,
  });
  final String sort;
  final ValueChanged<String> choose;
  final bool listed, collections;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return GlassMenuButton<String>(
      label: words.librarySortMenu,
      choose: choose,
      items: [
        GlassMenuItem(
          'covers',
          words.libraryViewCovers,
          Icons.grid_view_outlined,
          checked: !listed,
        ),
        GlassMenuItem(
          'list',
          words.libraryViewList,
          Icons.format_list_bulleted,
          checked: listed,
        ),
        null,
        for (final (key, name, icon) in [
          ('added', words.libraryNewestFirst, Icons.schedule),
          ('title', words.librarySortTitle, Icons.title),
          ('author', words.librarySortAuthor, Icons.history_edu_outlined),
        ])
          GlassMenuItem(key, name, icon, checked: sort == key),
        if (collections) ...[
          null,
          GlassMenuItem(
            'shelves',
            words.libraryCollections,
            Icons.collections_bookmark_outlined,
          ),
        ],
      ],
      child: SizedBox.square(
        dimension: 44,
        child: Center(
          child: WpGlyph(Icons.tune, size: 22, color: Tones.of(context).ink),
        ),
      ),
    );
  }
}
