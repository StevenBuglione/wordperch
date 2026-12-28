import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/activity.dart';
import '../../../data/api/models.g.dart' show HomeHighlight;
import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../data/home_rest.dart';
import '../../../domain/home_rows.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../book_labels.dart';
import '../../components.dart';
import '../../couch/activity.dart';
import '../../i18n/language.dart';
import '../../library_notice.dart';
import '../../library_session.dart';
import '../../loan_actions.dart';
import '../../plugins/views.dart';
import '../../shelves.dart';
import '../../watch/couch_rows.dart';
import '../home_feed.dart';
import '../home_moments.dart' show WeekOfReading;
import '../home_page.dart' show OpenPassage;
import '../home_sections.dart';
import '../home_words.dart';
import '../late_row.dart';
import '../link_again.dart';
import 'covers.dart';
import 'evening_desk.dart';
import 'helper_row.dart';
import 'hold_menu.dart';
import 'home_hero.dart';
import 'look.dart';
import 'moments.dart';
import 'reading_lane.dart';
import 'search.dart' show VisitPassage;
import 'shelf_page.dart';

class CouchHome extends StatefulWidget {
  const CouchHome(
    this.session,
    this.home, {
    required this.rows,
    required this.details,
    required this.read,
    required this.listen,
    required this.goOn,
    required this.library,
    required this.passage,
    required this.visit,
    super.key,
  });
  final LibrarySession session;
  final Discovery home;
  final HomeRows rows;
  final BookAction details, read, listen, goOn;
  final VoidCallback library;
  final OpenPassage passage;
  final VisitPassage visit;

  @override
  State<CouchHome> createState() => _CouchHomeState();
}

class _CouchHomeState extends State<CouchHome> {
  late HomeFeed _feed;
  late final _evening = EveningDesk(
    session,
    seen: () => mounted && (ModalRoute.of(context)?.isCurrent ?? true),
  )..show(home.featured);
  bool _films = false;

  LibrarySession get session => widget.session;
  Discovery get home => widget.home;

  @override
  void initState() {
    super.initState();
    _load();
  }

  void _load() {
    _feed = HomeFeed(session, home);
    _films = session.films.known;
  }

  @override
  void didUpdateWidget(CouchHome oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.home == home) return;
    _load();
    _evening.show(home.featured);
  }

  @override
  void dispose() {
    _evening.dispose();
    super.dispose();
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

  HomeRest get _rest => session.homeRest;

  Widget? _whenRead<T extends Object>(
    T? known,
    T? Function() later,
    Widget Function(T found) row,
  ) => switch (known) {
    final found? => row(found),
    null when session.offline => null,
    null => LateRow(_rest, () => later() != null, (_) => row(later()!)),
  };

  Widget? _own() => _whenRead(
    _feed.own,
    () => _rest.own,
    (own) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final MapEntry(:key, :value) in own.entries)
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
  );

  static bool _started(CatalogBook book) =>
      book.percent > 0 && book.percent < 100;

  static const _apart = {'catchup', 'highlight', 'week', 'also', 'personal'};
  static const _least = 5, _heroes = 6;

  Iterable<({String title, List<CatalogBook> books})> _shelves(
    String id,
  ) sync* {
    if (_apart.contains(id) || _feed.leavesOut(id)) return;
    final words = context.words;
    for (final row in home.groups[id] ?? const <BookRow>[]) {
      yield (
        title: switch (id) {
          'series' => words.libraryNextInYourSeries,
          'short' => words.libraryFinishTonight,
          _ => homeTitle(context.words, id, row.title),
        },
        books: row.books,
      );
    }
  }

  Iterable<({String title, List<CatalogBook> books})> get _all =>
      widget.rows.phoneLayout.expand(_shelves);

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
                ? continues(words, book)
                : words.libraryUpNext,
          ),
        for (final (:title, :books) in _all)
          if (books.length < _least)
            for (final book in books)
              (book: book, reason: borrowedLine(context, book) ?? title),
        for (final (:title, :books) in _all)
          if (books.length >= _least)
            for (final book in books.take(2))
              (book: book, reason: borrowedLine(context, book) ?? title),
        for (final book in home.titles.take(HomeShelf.most))
          (book: book, reason: words.libraryInYourLibrary),
      ])
        if (seen.add(one.book.id)) one,
    ].take(HomeShelf.most).toList();
  }

  static List<HeroBook> _large(List<HeroBook> first) {
    final open = first.where((one) => !one.book.silent);
    return (open.isEmpty ? first : open).take(_heroes).toList();
  }

  List<CatalogBook> _others(List<CatalogBook> books, Set<String> shown) {
    final left = books.where((book) => !shown.contains(book.id)).toList();
    return left.length < _least ? books : left;
  }

  CoverRef _coverOf(HomeHighlight mark) {
    for (final book in home.titles) {
      if (book.id == mark.bookId) return CoverRef.of(book);
    }
    return CoverRef(
      id: mark.bookId,
      title: mark.bookTitle,
      author: mark.author,
    );
  }

  Widget? _stopped() => switch (home.featured) {
    final book? when _started(book) && !book.silent && home.canRead =>
      StoppedHere(
        session,
        book,
        _evening.stop,
        open: () => widget.goOn(book),
        hold: (card) => showHoldMenu(card, session, book, widget.details),
      ),
    _ => null,
  };

  Widget? _week() => _whenRead<ReadingActivity>(
    _feed.week,
    () => _rest.week,
    (activity) => YourWeek(
      session,
      WeekOfReading.of(activity),
      () => unawaited(
        showPage<void>(context, CouchActivity(session, widget.details)),
      ),
    ),
  );

  List<Widget> _row(String id, Set<String> shown) => switch (id) {
    'personal' => [?_own()],
    'highlight' => [
      if (home.highlight case final mark? when !session.offline)
        MarkedQuote(session, mark, _coverOf(mark), () => widget.passage(mark)),
    ],
    'week' => [?_week()],
    _ => [
      for (final (:title, :books) in _shelves(id))
        if (books.length >= _least)
          _lane(
            title,
            _others(books, shown),
            all: id == 'recent' ? widget.library : null,
          ),
    ],
  };

  List<Widget> _lanes(BuildContext context, List<HeroBook> first) {
    final shown = {for (final one in first) one.book.id};
    final shelved = _all.any((row) => row.books.length >= _least);
    return [
      if (home.helpers case final found? when !session.offline)
        for (final helper in found.cards)
          CouchHelper(
            session,
            helper,
            widget.details,
            key: ValueKey(helper.id),
          ),
      ?_stopped(),
      if (!shelved && home.titles.length >= _least)
        _lane(
          context.words.libraryInYourLibrary,
          _others(home.titles, shown),
          all: widget.library,
        ),
      for (final id in widget.rows.phoneLayout) ..._row(id, shown),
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
    final unlinked = session.offline ? const <String>[] : home.linkAgain;
    if (!home.hasBooks) {
      return HomeStatus(session, home: home, reconnect: unlinked.isNotEmpty);
    }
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
              )
            else if (unlinked.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 136),
                child: CouchLinkAgain(unlinked),
              ),
            HomeHero(
              session,
              _large(first),
              evening: _evening,
              visit: widget.visit,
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
              start: home.canRead ? widget.goOn : widget.details,
              open: widget.details,
            ),
            gap(74),
            if (_films) CouchWatching(session, widget.details),
            ..._lanes(context, first),
          ],
        ),
      ),
    ]);
  }
}
