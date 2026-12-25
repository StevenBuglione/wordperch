import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../domain/home_rows.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../components.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../../library_notice.dart';
import '../../library_session.dart';
import '../../plugins/views.dart';
import '../../shelves.dart';
import '../home_feed.dart';
import '../home_page.dart' show OpenPassage;
import '../home_sections.dart';
import '../home_words.dart';
import 'covers.dart';
import 'home_hero.dart';
import 'look.dart';
import 'reading_lane.dart';
import 'shelf_page.dart';

class CouchHome extends StatefulWidget {
  const CouchHome(
    this.session,
    this.home, {
    required this.rows,
    required this.details,
    required this.read,
    required this.listen,
    required this.library,
    required this.passage,
    super.key,
  });
  final LibrarySession session;
  final Discovery home;
  final HomeRows rows;
  final BookAction details, read, listen;
  final VoidCallback library;
  final OpenPassage passage;

  @override
  State<CouchHome> createState() => _CouchHomeState();
}

class _CouchHomeState extends State<CouchHome> {
  late HomeFeed _feed;
  int? _wpm;

  LibrarySession get session => widget.session;
  Discovery get home => widget.home;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final wpm = StyleScope.pace(context).wpm;
    if (wpm == _wpm) return;
    _wpm = wpm;
    _feed = HomeFeed(session, home, wpm);
  }

  @override
  void didUpdateWidget(CouchHome oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.home != home) _feed = HomeFeed(session, home, _wpm!);
  }

  void _books(String title, List<CatalogBook> books) => unawaited(
    showPage<void>(context, CouchBooks(session, title, books, widget.details)),
  );

  Widget _lane(String title, List<CatalogBook> books, {VoidCallback? all}) {
    final more = books.length > HomeShelf.most;
    final run = all ?? (more ? () => _books(title, books) : null);
    return Padding(
      padding: const EdgeInsets.only(bottom: 80),
      child: BookLane(
        session,
        title,
        books.take(HomeShelf.most).toList(),
        widget.details,
        room: 420,
        all: run == null
            ? null
            : (name: context.words.libraryHomeSeeAll, run: run),
      ),
    );
  }

  Widget? _own() => switch (_feed.personal) {
    null => null,
    final load => FutureBuilder(
      future: load,
      builder: (context, found) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final MapEntry(:key, :value) in (found.data ?? const {}).entries)
            _lane(
              value.title,
              value.books,
              all: () => openCouchShelf(
                context,
                session,
                widget.details,
                key,
                value.title,
              ),
            ),
        ],
      ),
    ),
  };

  static bool _started(CatalogBook book) =>
      book.percent > 0 && book.percent < 100;

  static const _never = {'catchup', 'highlight', 'week', 'also', 'personal'};
  static const _least = 5, _heroes = 6;

  Iterable<({String id, String title, List<CatalogBook> books})>
  get _shelves sync* {
    final words = context.words;
    for (final id in widget.rows.phoneLayout) {
      if (_never.contains(id) || _feed.leavesOut(id)) continue;
      for (final row in home.groups[id] ?? const <BookRow>[]) {
        yield (
          id: id,
          title: switch (id) {
            'series' => words.libraryNextInYourSeries,
            'short' => words.libraryFinishTonight,
            _ => homeTitle(context, id, row.title),
          },
          books: row.books,
        );
      }
    }
  }

  List<HeroBook> get _first {
    final words = context.words;
    final seen = <String>{};
    return [
      for (final one in <HeroBook>[
        for (final book in [
          ?home.featured,
          for (final row in home.groups['also'] ?? const <BookRow>[])
            ...row.books,
        ])
          (
            book: book,
            reason: _started(book)
                ? words.libraryContinueReading
                : words.libraryUpNext,
          ),
        for (final (id: _, :title, :books) in _shelves)
          if (books.length < _least)
            for (final book in books) (book: book, reason: title),
        for (final (id: _, :title, :books) in _shelves)
          if (books.length >= _least)
            for (final book in books.take(2)) (book: book, reason: title),
        for (final book in home.titles.take(HomeShelf.most))
          (book: book, reason: words.libraryInYourLibrary),
      ])
        if (seen.add(one.book.id)) one,
    ].take(HomeShelf.most).toList();
  }

  List<CatalogBook> _others(List<CatalogBook> books, Set<String> shown) {
    final left = books.where((book) => !shown.contains(book.id)).toList();
    return left.length < _least ? books : left;
  }

  List<Widget> _lanes(BuildContext context, List<HeroBook> first) {
    final words = context.words;
    final shown = {for (final one in first) one.book.id};
    final rows = [
      for (final (:id, :title, :books) in _shelves)
        if (books.length >= _least)
          _lane(
            title,
            _others(books, shown),
            all: id == 'recent' ? widget.library : null,
          ),
    ];
    return [
      if (widget.rows.visible['upnext'] ?? true) ?_own(),
      if (rows.isEmpty && home.titles.length >= _least)
        _lane(
          words.libraryInYourLibrary,
          _others(home.titles, shown),
          all: widget.library,
        ),
      ...rows,
      if (!session.offline)
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
          child: CouchBand(
            child: PluginSurface(PluginViews(session.api, PluginSlot.home)),
          ),
        ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    if (!home.hasBooks) return HomeStatus(session, home: home);
    final first = _first;
    final words = context.words;
    return CouchScroll(memory: 'tv-home', [
      SliverToBoxAdapter(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (home.offline)
              Padding(
                padding: const EdgeInsets.only(top: 136),
                child: CouchNote(
                  words.clientLibraryOffline,
                  icon: Icons.cloud_off,
                ),
              ),
            HomeHero(
              session,
              first.take(_heroes).toList(),
              details: widget.details,
              read: home.canRead ? widget.read : null,
              listen: home.canRead ? widget.listen : null,
            ),
            gap(16),
            ReadingLane(
              session,
              first.any((one) => _started(one.book))
                  ? words.couchContinueReading
                  : words.libraryUpNext,
              [for (final one in first) one.book],
              start: home.canRead ? widget.listen : widget.details,
              open: widget.details,
            ),
            gap(74),
            ..._lanes(context, first),
          ],
        ),
      ),
    ]);
  }
}
