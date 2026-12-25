import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/activity.dart';
import '../../data/api/models.g.dart' show HomeHighlight;
import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../domain/home_rows.dart';
import '../../domain/wire_values.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../activity_page.dart';
import '../collections/arrange.dart';
import '../collections/shelf_index.dart';
import '../components.dart';
import '../composer/hub.dart' show ChatHub;
import '../cover_grid.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_notice.dart';
import '../library_session.dart';
import '../on_tv.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../returning/home_card.dart';
import '../shelves.dart';
import 'book_shelf.dart';
import 'empty_shelf.dart';
import 'home_moments.dart';
import 'home_opening.dart';
import 'home_sections.dart';
import 'home_words.dart';
import 'parts.dart';
import 'reading_length.dart';

typedef OpenPassage = void Function(HomeHighlight mark);

class FrontHome extends StatefulWidget {
  const FrontHome(
    this.session,
    this.home, {
    required this.rows,
    required this.details,
    required this.read,
    required this.listen,
    required this.library,
    required this.passage,
    required this.refresh,
    this.talk,
    this.scroll,
    super.key,
  });
  final LibrarySession session;
  final Discovery home;
  final HomeRows rows;
  final BookAction details, read, listen;
  final VoidCallback library;
  final OpenPassage passage;
  final ChatHub? talk;
  final Future<void> Function() refresh;
  final ScrollController? scroll;

  static const few = 8;

  @override
  State<FrontHome> createState() => _FrontHomeState();
}

class _FrontHomeState extends State<FrontHome> {
  final _series = <String, Future<Json?>>{};
  Future<ReadingActivity?>? _activity;
  Future<Map<String, BookRow>>? _personal;
  int? _wpm;

  LibrarySession get session => widget.session;
  Discovery get home => widget.home;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final wpm = StyleScope.pace(context).wpm;
    if (wpm == _wpm) return;
    _wpm = wpm;
    _load();
  }

  @override
  void didUpdateWidget(FrontHome oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.home != home) _load();
  }

  void _load() {
    _series.clear();
    _activity = session.offline
        ? null
        : Activity(
            session.api,
          ).read().then<ReadingActivity?>((v) => v, onError: (_) => null);
    _personal = session.offline
        ? null
        : session
              .personal(_wpm!)
              .then((rows) => rows, onError: (_) => <String, BookRow>{});
  }

  Future<Json?> _facts(String book) => _series[book] ??= session.offline
      ? Future.value()
      : session.catalog
            .details(book)
            .then((Json v) => v['series'] as Json?, onError: (_) => null);

  void _all(String title, List<CatalogBook> books) => unawaited(
    showBookGrid(context, title, CoverGrid(session, books, widget.details)),
  );

  bool get _small => !home.offline && home.titles.length < FrontHome.few;

  static const _guesses = {'short', 'authors', 'because', 'recent', 'shelf'};

  List<Widget> _sections(BuildContext context) => [
    for (final id in widget.rows.phoneLayout)
      if (!(_small && _guesses.contains(id))) ..._section(context, id),
    if (_small) ?_onShelf(context),
  ];

  List<Widget> _section(BuildContext context, String id) {
    final words = context.words;
    final rows = home.groups[id] ?? const <BookRow>[];
    return switch (id) {
      'catchup' => const [],
      'personal' => [?_ownShelves()],
      'highlight' => [
        if (home.highlight case final mark? when !session.offline)
          MarkedLine(mark, () => widget.passage(mark)),
      ],
      'week' => [?_week()],
      'series' => [
        for (final row in rows)
          NextInSeries(session, row.books, widget.details, _facts),
      ],
      'short' => [
        for (final row in rows)
          HomeShelf(
            session,
            words.libraryFinishTonight,
            row.books,
            widget.details,
            timed: true,
          ),
      ],
      'also' => [for (final row in rows) _alsoOpen(context, row.books)],
      'lead' || 'season' => [
        for (final row in rows)
          SeasonFeature(
            session,
            row,
            widget.details,
            () => _all(homeTitle(context, id, row.title), row.books),
          ),
      ],
      _ => [
        for (final row in rows)
          HomeShelf(
            session,
            homeTitle(context, id, row.title),
            row.books,
            widget.details,
            all: switch (id) {
              'upnext' => () => unawaited(
                showPage<void>(
                  context,
                  Arrange(session, upNext: true),
                  location: const ReaderLocation([
                    'shelf',
                    'upnext',
                  ], 'Up next'),
                ),
              ),
              'recent' => widget.library,
              _ when row.books.length > HomeShelf.most => () => _all(
                homeTitle(context, id, row.title),
                row.books,
              ),
              _ => null,
            },
          ),
      ],
    };
  }

  Widget _rows(String title, List<CatalogBook> books, {VoidCallback? all}) =>
      Column(
        children: [
          FrontHeading(title, open: all),
          for (final (i, book) in books.indexed)
            ShelfRow(
              session,
              book,
              widget.details,
              standing: placeStanding(context, book),
              last: i == books.length - 1,
            ),
        ],
      );

  Widget _alsoOpen(BuildContext context, List<CatalogBook> books) {
    final title = context.words.libraryAlsoOpen;
    return _rows(
      title,
      books.take(3).toList(),
      all: books.length > 3 ? () => _all(title, books) : null,
    );
  }

  Widget? _onShelf(BuildContext context) {
    final shown = {
      home.featured?.id,
      for (final id in const ['also', 'series', 'upnext', 'borrowed'])
        for (final row in home.groups[id] ?? const <BookRow>[])
          for (final book in row.books) book.id,
    };
    final rest = [
      for (final book in home.titles)
        if (!shown.contains(book.id)) book,
    ];
    return rest.isEmpty ? null : _rows(context.words.libraryAlsoOnShelf, rest);
  }

  Widget? _ownShelves() => switch (_personal) {
    null => null,
    final load => FutureBuilder(
      future: load,
      builder: (context, found) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final MapEntry(:key, :value) in (found.data ?? const {}).entries)
            _spaced(
              HomeShelf(
                session,
                value.title,
                value.books,
                widget.details,
                all: () => openShelf(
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

  Widget? _week() => switch (_activity) {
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
          WeekOfReading(
            days,
            () => unawaited(
              showPage<void>(context, ActivityPage(session, widget.details)),
            ),
          ),
        );
      },
    ),
  };

  static bool _spacesItself(Widget section) => section is FutureBuilder;

  static Widget _spaced(Widget child) =>
      Padding(padding: const EdgeInsets.only(top: 46), child: child);

  Widget? _return() {
    final (book, returning) = (home.featured, home.returning);
    if (book == null || returning == null || !home.canRead) return null;
    if (session.offline || !returning.showsAt(DateTime.now())) return null;
    final talk = widget.talk;
    return ListenableBuilder(
      listenable: Listenable.merge([talk?.live]),
      builder: (context, _) => ReturnCard(
        session,
        book,
        returning,
        read: () => widget.read(book),
        talk: talk == null || !talk.live.mayTalk
            ? null
            : (reason) => unawaited(talk.talkAbout(book, reason)),
      ),
    );
  }

  Widget _offline(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 8, UiEdge.page, 0),
    child: Row(
      spacing: 10,
      children: [
        WpGlyph(Icons.cloud_off, size: 20, color: quiet(context)),
        Expanded(
          child: text(
            context.words.clientLibraryOffline,
            PhoneText.second.size,
            color: quiet(context),
          ),
        ),
      ],
    ),
  );

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: const PhoneHomeTitle(),
    (context, status) => RefreshIndicator(
      edgeOffset: status,
      onRefresh: widget.refresh,
      child: ListView(
        key: const PageStorageKey('discovery'),
        controller: widget.scroll,
        clipBehavior: Clip.none,
        physics: const AlwaysScrollableScrollPhysics(),
        padding: EdgeInsets.only(
          top: status,
          bottom: PhoneChrome.clearanceOf(context) + 24,
        ),
        children: home.hasBooks
            ? [
                if (home.offline)
                  _offline(context)
                else if (session.arriving case final late?)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: LateLine(late),
                  ),
                if (home.featured case final book?)
                  HomeOpening(
                    session,
                    book,
                    details: widget.details,
                    read: home.canRead ? widget.read : null,
                    listen: home.canRead ? widget.listen : null,
                  ),
                ?_return(),
                if (!session.api.isDisplay) OnTv(session),
                for (final section in _sections(context))
                  _spacesItself(section) ? section : _spaced(section),
              ]
            : [EmptyShelf(session, arriving: session.arriving)],
      ),
    ),
  );
}
