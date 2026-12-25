import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../collection_page.dart' show showGroup;
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../looks_again.dart';
import '../../shelves.dart';
import '../empty_shelf.dart';
import '../library_shelf.dart';
import '../parts.dart';
import '../seated_cover.dart';
import 'book_feed.dart';
import 'feed_grid.dart';
import 'group_cells.dart';
import 'groups.dart';
import 'look.dart';

class CouchLibrary extends StatefulWidget {
  const CouchLibrary(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;

  @override
  State<CouchLibrary> createState() => _CouchLibraryState();
}

class _CouchLibraryState extends State<CouchLibrary> {
  late final _feed = BookFeed(widget.session);
  LibraryShelf? _shelf;
  Object? _problem;
  int _request = 0;

  LibrarySession get session => widget.session;

  @override
  void initState() {
    super.initState();
    session.addListener(_load);
    unawaited(_load());
  }

  @override
  void dispose() {
    session.removeListener(_load);
    _feed.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final now = ++_request;
    try {
      final found = await LibraryShelf.load(session, 'added', rows: 12);
      if (!mounted || now != _request) return;
      setState(() {
        _shelf = found;
        _problem = null;
      });
    } on Object catch (error) {
      if (mounted && now == _request) setState(() => _problem = error);
    }
  }

  void _group(CollectionRef one) =>
      unawaited(showGroup(context, session, widget.open, one.type, one.id));

  ({String name, VoidCallback run}) _all(Widget page, List<String> address) => (
    name: context.words.libraryHomeSeeAll,
    run: () => unawaited(
      showPage<void>(context, page, location: ReaderLocation(address)),
    ),
  );

  List<Widget> _lanes(BuildContext context, LibraryShelf shelf) {
    final words = context.words;
    Widget groups(GroupType type) => CouchGroups(session, widget.open, type);
    return [
      _States(session, shelf.tiles, _state),
      if (shelf.series.isNotEmpty)
        PileLane(session, words.librarySeries, [
          for (final one in shelf.series) groupPile(context, one, _group),
        ], all: _all(groups(GroupType.series), const ['series'])),
      if (shelf.collections.isNotEmpty)
        PileLane(
          session,
          words.libraryCollections,
          shelfPiles(context, session, widget.open, shelf.collections),
          all: _all(CouchCollections(session, widget.open), const [
            'library',
            'shelves',
          ]),
        ),
      if (shelf.authors.isNotEmpty)
        PileLane(session, words.libraryAuthors, [
          for (final one in shelf.authors) groupPile(context, one, _group),
        ], all: _all(groups(GroupType.author), const ['authors'])),
    ];
  }

  void _state(String status, String title) => unawaited(
    showPage<void>(
      context,
      CouchStatus(session, widget.open, status, title),
      location: ReaderLocation(['library', status], title),
    ),
  );

  Widget _books(BuildContext context, LibraryShelf shelf) => SliverToBoxAdapter(
    child: CouchBand(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: CouchHeading(
              context.words.libraryAllBooksCount(
                shelf.total,
                grouped(context, shelf.total),
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.only(right: CouchSize.edge, bottom: 28),
            child: ListenableBuilder(
              listenable: _feed,
              builder: (context, _) => CouchSort<String>(
                bookSorts(context),
                _feed.sort,
                _feed.arrange,
              ),
            ),
          ),
        ],
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final shelf = _shelf;
    if (shelf == null) {
      return _problem == null
          ? const CouchWaiting()
          : Center(child: Notice(humanError(_problem!), retry: _load));
    }
    return LooksAgain(
      arriving: session.offline ? null : shelf.arriving,
      shown: shelf.total,
      look: _load,
      child: shelf.total == 0
          ? EmptyShelf(session, arriving: shelf.arriving)
          : CouchScroll(memory: 'tv-library', [
              SliverToBoxAdapter(
                child: SizedBox(height: MediaQuery.paddingOf(context).top + 6),
              ),
              if (!shelf.isSmall)
                SliverList.list(
                  children: [
                    for (final lane in _lanes(context, shelf))
                      Padding(
                        padding: const EdgeInsets.only(
                          bottom: CouchSize.between,
                        ),
                        child: lane,
                      ),
                  ],
                ),
              _books(context, shelf),
              FeedGrid(session, _feed, widget.open),
            ]),
    );
  }
}

class _States extends StatelessWidget {
  const _States(this.session, this.tiles, this.open);
  final LibrarySession session;
  final Map<String, ShelfTile> tiles;
  final void Function(String status, String title) open;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final shown = [
      for (final (status, name) in [
        ('reading', words.libraryFilterReading),
        ('unread', words.libraryUnreadShort),
        ('finished', words.libraryFilterFinished),
      ])
        if (tiles[status] case final tile?) (status, name, tile),
    ];
    if (shown.isEmpty) return const SizedBox.shrink();
    final room = MediaQuery.sizeOf(context).width - CouchSize.edge * 2;
    return CouchShelf(
      memory: 'states',
      first: true,
      count: shown.length,
      width: (room - CouchSize.space * 2) / 3,
      height: 212,
      name: (i) => '${shown[i].$2}, ${bookCount(context, shown[i].$3.count)}',
      open: (i) => open(shown[i].$1, shown[i].$2),
      cell: (context, i) => _tile(context, shown[i].$2, shown[i].$3),
    );
  }

  Widget _tile(BuildContext context, String name, ShelfTile tile) => Lifted(
    radius: UiCorner.sheet,
    by: 1.035,
    child: LitInk(
      Standing.of(context),
      child: Builder(
        builder: (context) => Container(
          padding: const EdgeInsets.fromLTRB(34, 28, 30, 28),
          decoration: BoxDecoration(
            color: Standing.of(context)
                ? Tones.of(context).canvas
                : Color.alphaBlend(
                    Tones.of(context).ink.withValues(alpha: .1),
                    Tones.of(context).canvas,
                  ),
            borderRadius: BorderRadius.circular(UiCorner.sheet),
          ),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(name, 37, weight: FontWeight.w700, tracking: -.8),
                    text(
                      grouped(context, tile.count),
                      33,
                      color: quiet(context),
                    ),
                  ],
                ),
              ),
              Standing(
                false,
                child: CoverPile(session, tile.books, 150, step: 26),
              ),
            ],
          ),
        ),
      ),
    ),
  );
}

class CouchStatus extends StatefulWidget {
  const CouchStatus(
    this.session,
    this.open,
    this.status,
    this.title, {
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final String status, title;

  @override
  State<CouchStatus> createState() => _CouchStatusState();
}

class _CouchStatusState extends State<CouchStatus> {
  late final _feed = BookFeed(widget.session, status: widget.status);

  @override
  void dispose() {
    _feed.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _feed,
    builder: (context, _) => CouchPage(
      widget.session,
      _feed.at(0),
      Builder(
        builder: (context) => CouchScroll([
          CouchTop.sliver(
            context,
            widget.title,
            note: _feed.waiting ? null : bookCount(context, _feed.count),
            trailing: CouchSort<String>(
              bookSorts(context),
              _feed.sort,
              _feed.arrange,
            ),
          ),
          FeedGrid(widget.session, _feed, widget.open, first: true),
        ]),
      ),
    ),
  );
}
