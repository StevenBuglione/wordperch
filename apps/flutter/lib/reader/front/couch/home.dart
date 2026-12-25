import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../domain/home_rows.dart';
import '../../../ui/couch/bands.dart';
import '../../activity_page.dart';
import '../../components.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../../library_notice.dart';
import '../../library_session.dart';
import '../../plugins/views.dart';
import '../../shelves.dart';
import '../home_feed.dart';
import '../home_moments.dart';
import '../home_page.dart' show OpenPassage;
import '../home_sections.dart';
import '../home_words.dart';
import 'covers.dart';
import 'home_hero.dart';
import 'home_lanes.dart';
import 'look.dart';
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

  ({String name, VoidCallback run}) _all(VoidCallback run) =>
      (name: context.words.libraryHomeSeeAll, run: run);

  void _books(String title, List<CatalogBook> books) => unawaited(
    showPage<void>(context, CouchBooks(session, title, books, widget.details)),
  );

  Widget _lane(
    String title,
    List<CatalogBook> books, {
    CoverWords says = CoverWords.author,
    String? why,
    VoidCallback? all,
  }) {
    final more = books.length > HomeShelf.most;
    return BookLane(
      session,
      title,
      books.take(HomeShelf.most).toList(),
      widget.details,
      why: why,
      says: says,
      all: all != null
          ? _all(all)
          : more
          ? _all(() => _books(title, books))
          : null,
    );
  }

  List<Widget> _section(BuildContext context, String id) {
    final words = context.words;
    final rows = home.groups[id] ?? const <BookRow>[];
    return switch (id) {
      'catchup' => const [],
      'personal' => [?_own()],
      'highlight' => [
        if (home.highlight case final mark? when !session.offline)
          QuoteLane(mark, () => widget.passage(mark)),
      ],
      'week' => [?_week()],
      'series' => [
        for (final row in rows)
          SeriesLane(session, row.books, widget.details, _feed.facts),
      ],
      'short' => [
        for (final row in rows)
          _lane(words.libraryFinishTonight, row.books, says: CoverWords.time),
      ],
      'also' => [
        for (final row in rows)
          _lane(words.libraryAlsoOpen, row.books, says: CoverWords.place),
      ],
      _ => [
        for (final row in rows)
          _lane(
            homeTitle(context, id, row.title),
            row.books,
            why: id == 'season' || id == 'lead'
                ? homeWhy(context, row.reason)
                : null,
            all: id == 'recent' ? widget.library : null,
          ),
      ],
    };
  }

  Widget? _own() => switch (_feed.personal) {
    null => null,
    final load => FutureBuilder(
      future: load,
      builder: (context, found) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final MapEntry(:key, :value) in (found.data ?? const {}).entries)
            _spaced(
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
            ),
        ],
      ),
    ),
  };

  Widget? _week() => switch (_feed.activity) {
    null => null,
    final load => FutureBuilder(
      future: load,
      builder: (context, found) {
        final activity = found.data;
        if (activity == null) return const SizedBox.shrink();
        final days = WeekOfReading.of(activity);
        if (days.every((day) => day.minutes == 0)) {
          return const SizedBox.shrink();
        }
        return _spaced(
          WeekLane(
            days,
            () => unawaited(
              showPage<void>(context, ActivityPage(session, widget.details)),
            ),
          ),
        );
      },
    ),
  };

  static Widget _spaced(Widget child) => Padding(
    padding: const EdgeInsets.only(bottom: CouchSize.between),
    child: child,
  );

  static const _full = 7;

  Widget? _whole(BuildContext context) {
    if (_feed.small || home.offline) return null;
    final first = widget.rows.phoneLayout
        .where((id) => !_feed.leavesOut(id))
        .expand((id) => home.groups[id] ?? const <BookRow>[])
        .firstOrNull;
    if (first != null && first.books.length >= _full) return null;
    return _spaced(
      _lane(context.words.libraryInYourLibrary, [
        for (final book in home.titles)
          if (book.id != home.featured?.id) book,
      ], all: widget.library),
    );
  }

  List<Widget> _lanes(BuildContext context) {
    final rest = _feed.small ? _feed.alsoOnShelf : const <CatalogBook>[];
    return [
      ?_whole(context),
      for (final id in widget.rows.phoneLayout)
        if (!_feed.leavesOut(id))
          for (final section in _section(context, id))
            section is FutureBuilder ? section : _spaced(section),
      if (rest.isNotEmpty)
        _spaced(
          _lane(context.words.libraryAlsoOnShelf, rest, says: CoverWords.place),
        ),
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
    final top = MediaQuery.paddingOf(context).top;
    return CouchScroll(memory: 'tv-home', [
      if (home.offline || home.featured == null)
        SliverToBoxAdapter(child: SizedBox(height: top)),
      SliverToBoxAdapter(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (home.offline)
              Padding(
                padding: const EdgeInsets.only(bottom: 24),
                child: CouchNote(
                  context.words.clientLibraryOffline,
                  icon: Icons.cloud_off,
                ),
              ),
            if (home.featured case final book?)
              CouchHero(
                session,
                book,
                details: widget.details,
                read: home.canRead ? widget.read : null,
                listen: home.canRead ? widget.listen : null,
                returning: home.returning,
              ),
            ..._lanes(context),
          ],
        ),
      ),
    ]);
  }
}
