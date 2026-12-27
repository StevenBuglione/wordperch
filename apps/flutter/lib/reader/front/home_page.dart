import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/activity.dart';
import '../../data/api/models.g.dart' show HomeHighlight;
import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../domain/home_rows.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../activity_page.dart';
import '../collections/arrange.dart';
import '../collections/shelf_index.dart';
import '../components.dart';
import '../composer/hub.dart' show ChatHub;
import '../cover_grid.dart';
import '../device_style.dart';
import '../helpers/on_home.dart';
import '../i18n/language.dart';
import '../library_notice.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../returning/home_card.dart';
import '../shelves.dart';
import '../watch/phone_rows.dart';
import '../wide/arrows.dart';
import '../wide/home.dart';
import '../wide/home_beside.dart';
import '../wide/opening.dart';
import '../wide/parts.dart';
import 'book_shelf.dart';
import 'empty_shelf.dart';
import 'home_feed.dart';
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

  static const few = HomeFeed.few;

  @override
  State<FrontHome> createState() => _FrontHomeState();
}

class _FrontHomeState extends State<FrontHome> {
  late HomeFeed _feed;
  int? _wpm;
  bool _films = false;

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
    _feed = HomeFeed(session, home, _wpm!);
    _films = session.films.known;
  }

  void _all(String title, List<CatalogBook> books) => unawaited(
    showBookGrid(
      context,
      title,
      CoverGrid(session, books, widget.details, framed: true),
    ),
  );

  List<Widget> _sections(BuildContext context) => [
    for (final id in widget.rows.phoneLayout)
      if (!_feed.leavesOut(id)) ..._section(context, id),
    if (_feed.small) ?_onShelf(context),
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
          NextInSeries(session, row.books, widget.details, _feed.facts),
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
              'upnext' => _arrange,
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
    final rest = _feed.alsoOnShelf;
    return rest.isEmpty ? null : _rows(context.words.libraryAlsoOnShelf, rest);
  }

  Widget? _ownShelves() => switch (_feed.personal) {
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

  Widget? _week() => switch (_feed.activity) {
    null => null,
    final load => _weekOf(load, headed: displayOf(context).abreast),
  };

  Widget _weekOf(Future<ReadingActivity?> load, {required bool headed}) =>
      FutureBuilder(
        future: load,
        builder: (context, found) {
          final activity = found.data;
          if (activity == null) return const SizedBox.shrink();
          final days = WeekOfReading.of(activity);
          if (days.every((day) => day.minutes == 0)) {
            return const SizedBox.shrink();
          }
          return _own(
            WeekOfReading(
              days,
              () => unawaited(
                showPage<void>(context, ActivityPage(session, widget.details)),
              ),
              headed: headed,
            ),
          );
        },
      );

  List<BesidePart> _beside(BuildContext context) {
    final words = context.words;
    if (!HomeBeside.fits(context)) return const [];
    return HomeBeside.choose(
      home,
      widget.rows.phoneLayout,
      title: (id) => switch (id) {
        'also' => words.libraryAlsoOpen,
        'series' => words.libraryNextInYourSeries,
        _ => homeTitle(context, id, ''),
      },
      all: (id, books) => id == 'upnext'
          ? _arrange
          : () => _all(homeTitle(context, id, words.libraryAlsoOpen), books),
    );
  }

  void _arrange() => unawaited(
    showPage<void>(
      context,
      Arrange(session, upNext: true),
      location: const ReaderLocation(['shelf', 'upnext'], 'Up next'),
    ),
  );

  List<HomeSection> _wide(BuildContext context, Set<String> placed) => [
    for (final id in widget.rows.phoneLayout)
      if (!_feed.leavesOut(id) && !placed.contains(id))
        for (final child in _section(context, id))
          (id: id, child: child, shelf: child is HomeShelf || id == 'personal'),
    if (_feed.small)
      if (_onShelf(context) case final rest?)
        (id: 'rest', child: rest, shelf: false),
  ];

  static bool _spacesItself(Widget section) => section is FutureBuilder;

  Widget _own(Widget child) =>
      displayOf(context).abreast ? child : _spaced(child);

  static Widget _spaced(Widget child) =>
      Padding(padding: const EdgeInsets.only(top: 46), child: child);

  Widget _watching(BuildContext context) {
    final row = PhoneWatching(session, widget.details, films: _films);
    return displayOf(context).abreast ? WideRow(row, bleeds: true) : row;
  }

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
  Widget build(BuildContext context) => _page(context, _beside(context));

  Widget _page(BuildContext context, List<BesidePart> beside) => ReachTop(
    heading: displayOf(context).abreast
        ? WideTitle(context.words.appTabHome)
        : const PhoneHomeTitle(),
    (context, status) => RefreshIndicator(
      edgeOffset: status,
      onRefresh: widget.refresh,
      child: ArrowReach(
        ListView(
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
                  if (home.featured case final book?
                      when displayOf(context).abreast)
                    WideOpening(
                      session,
                      book,
                      passage: home.passage,
                      beside: beside.isEmpty
                          ? null
                          : HomeBeside(session, beside, widget.details),
                      details: widget.details,
                      read: home.canRead ? widget.read : null,
                      listen: home.canRead ? widget.listen : null,
                    )
                  else if (home.featured case final book?)
                    HomeOpening(
                      session,
                      book,
                      details: widget.details,
                      read: home.canRead ? widget.read : null,
                      listen: home.canRead ? widget.listen : null,
                    ),
                  ?_return(),
                  if (!home.offline && !session.offline) _watching(context),
                  if (home.helpers case final found? when !session.offline) ...[
                    if (found.offer ?? false)
                      HomeSpan(
                        HelperOffer(
                          session,
                          widget.details,
                          book: home.shortRead,
                        ),
                      ),
                    for (final helper in found.cards)
                      HomeSpan(
                        HelperShelf(session, helper, widget.details),
                        shelf: helper.card.quote == null,
                      ),
                  ],
                  if (displayOf(context).abreast)
                    WideSections(
                      _wide(context, {for (final part in beside) part.id}),
                    )
                  else
                    for (final section in _sections(context))
                      _spacesItself(section) ? section : _spaced(section),
                ]
              : [EmptyShelf(session, arriving: session.arriving)],
        ),
      ),
    ),
  );
}
