import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/panel.dart';
import '../../again.dart';
import '../../book_actions.dart';
import '../../book_overview.dart';
import '../../book_year.dart';
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../listening/recorded_line.dart';
import '../../loan_actions.dart';
import '../../plugins/views.dart';
import '../../reading_spot.dart';
import '../../shelves.dart';
import '../../watch/couch_rows.dart';
import '../parts.dart';
import '../reading_length.dart';
import '../series_order.dart';
import 'chapter_place.dart';
import 'chapters.dart';
import 'covers.dart';
import 'details.dart';
import 'here_time.dart';
import 'hero.dart';
import 'look.dart';
import 'nearing.dart';
import 'tales.dart';
import 'ways.dart';

class CouchBook extends StatefulWidget {
  const CouchBook(
    this.session,
    this.book,
    this.view, {
    required this.read,
    required this.listen,
    required this.section,
    required this.more,
    required this.open,
    required this.retry,
    this.writer,
    this.series,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final Future<Details> view;
  final BookAction read, listen, open;
  final ValueChanged<String> section;
  final void Function(BuildContext button, List<BookMenuDoor> doors) more;
  final VoidCallback retry;
  final ValueChanged<String>? writer;
  final VoidCallback? Function(Details details)? series;

  @override
  State<CouchBook> createState() => _CouchBookState();
}

class _CouchBookState extends State<CouchBook> {
  static const _chapters = 233.0, _tabbed = 133.0, _titleTop = 44.0;

  final _scroll = ScrollController();
  final _band = GlobalKey<CouchBandState>();
  final _near = Nearing();
  double _room = _chapters;

  LibrarySession get session => widget.session;
  CatalogBook get book => widget.book;

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_moved);
  }

  @override
  void dispose() {
    _scroll.dispose();
    _near.dispose();
    super.dispose();
  }

  void _moved() {
    final at = _band.currentState?.place;
    if (at == null) return;
    final goal = at - _room;
    _near.set(goal <= 0 ? 0 : _scroll.offset / goal, _scroll.offset - goal);
  }

  @override
  Widget build(BuildContext context) => CouchPage(
    session,
    book,
    FutureBuilder<Details>(
      future: widget.view,
      builder: (context, found) => ValueListenableBuilder(
        valueListenable: session.readingSpot,
        builder: (context, spot, _) => _page(
          context,
          found.data,
          spot?.book.id == book.id ? spot : null,
          found.hasError && !found.hasData ? found.error : null,
        ),
      ),
    ),
  );

  Widget _page(
    BuildContext context,
    Details? details,
    ReadingSpot? saved,
    Object? failed,
  ) => Stack(
    fit: StackFit.expand,
    children: [
      NearFade(_near, child: const _Dusk()),
      CouchScroll(controller: _scroll, [
        SliverToBoxAdapter(
          child: NearFade(
            _near,
            leaves: true,
            child: _scene(context, details, saved),
          ),
        ),
        if (failed != null)
          SliverToBoxAdapter(child: CouchNote(humanError(failed)))
        else if (details != null)
          SliverToBoxAdapter(child: _below(context, details, saved)),
      ]),
      Positioned(
        top: _titleTop,
        left: CouchSize.edge,
        right: CouchSize.edge,
        child: IgnorePointer(
          child: ExcludeSemantics(
            child: NearFade(
              _near,
              passes: true,
              child: _title(details?.book ?? book),
            ),
          ),
        ),
      ),
    ],
  );

  Widget _title(CatalogBook shown) => SizedBox(
    height: 118,
    child: FittedBox(
      fit: BoxFit.scaleDown,
      child: text(
        shown.title,
        96,
        weight: FontWeight.w800,
        tracking: -3,
        height: 1.2,
        lines: 1,
      ),
    ),
  );

  Widget _scene(BuildContext context, Details? details, ReadingSpot? saved) {
    final words = context.words;
    final shown = details?.book ?? book;
    final said = details?.about['summary'];
    final gone = details?.unavailable ?? false;
    return CouchBand(
      child: CouchHeroPage(
        session,
        shown,
        height: 1010,
        floor: 877,
        coverTop: 92,
        cover: 720,
        opened: true,
        most: 5,
        tale: details == null ? null : BookTale.whole(shown, details),
        badge: (context, tale) => [
          ?borrowedLine(context, shown),
          ?tale.place(words),
        ],
        first: (_, tale) => [
          ?shown.author ?? details?.writers.firstOrNull,
          ...tale.genres,
        ],
        second: (context, tale) => [
          if (shown.over) finishedOn(context, shown.finishedAt),
          if (tale.year case final year?) yearName(context, year),
          if (tale.words case final count?)
            words.composerPastedWords(grouped(context, count)),
          if (shown.recording case final copy?)
            ...RecordedLine.facts(context, copy)
          else
            ?tale.length(context),
        ],
        ways: Row(
          spacing: 28,
          children: [
            CouchWays(
              session,
              shown,
              read: details != null && !details.canRead ? null : widget.read,
              listen: gone ? null : widget.listen,
              more: (button) => widget.more(button, _doors(words, details)),
              here: HereTime.listening(context, shown, percent: saved?.percent),
              about: details != null && said is String && said.trim().isNotEmpty
                  ? () => unawaited(
                      showCouchPanel<void>(
                        context,
                        dismiss: words.commonClose,
                        builder: (_) => _About(said.trim(), details),
                      ),
                    )
                  : null,
            ),
            if (gone)
              ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 760),
                child: text(
                  words.libraryBookUnavailableWhy,
                  26,
                  height: 1.3,
                  lines: 2,
                ),
              ),
          ],
        ),
      ),
    );
  }

  List<BookMenuDoor> _doors(ReaderStrings words, Details? details) {
    if (details == null) return const [];
    final author = details.book.author ?? details.writers.firstOrNull;
    final visit = widget.writer, series = widget.series?.call(details);
    return [
      if (visit != null && author != null)
        (
          name: words.libraryBookBy(author),
          icon: Icons.history_edu_outlined,
          open: () => visit(author),
        ),
      if (series != null)
        (
          name: BookTale.heading(words, details.series['name'] as String?),
          icon: Icons.auto_awesome_motion_outlined,
          open: series,
        ),
      (
        name: words.addingDetails,
        icon: Icons.info_outline,
        open: () => unawaited(
          showCouchPanel<void>(
            context,
            dismiss: words.commonClose,
            builder: (_) => CouchDetails(details),
          ),
        ),
      ),
    ];
  }

  Widget _below(BuildContext context, Details details, ReadingSpot? saved) {
    final words = context.words;
    final series = booksIn(details.series, 'books');
    final all = series.isEmpty ? null : widget.series?.call(details);
    final parts = partsOf(details);
    const between = SizedBox(height: 78);
    final chapters = details.chapters.isNotEmpty && details.opens;
    _room = parts.isEmpty ? _chapters : _tabbed;
    final below = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (chapters) ...[
          CouchBand(
            key: _band,
            room: _room,
            child: ChapterCards(
              session,
              details,
              widget.section,
              parts: parts,
              near: _near,
              place: ChapterPlace.of(details, saved),
            ),
          ),
          between,
        ],
        if (!session.offline) CouchFilmsOfBook(session, book.id, widget.open),
        if (series.length > 1) ...[
          BookLane(
            session,
            BookTale.heading(words, details.series['name'] as String?),
            series,
            widget.open,
            start: series.indexWhere((one) => one.id == book.id) + 1,
            memory: 'book-series',
            all: all == null ? null : (name: words.libraryHomeSeeAll, run: all),
          ),
          between,
        ],
        if (!session.offline)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
            child: CouchBand(
              child: PluginSurface(
                PluginViews(session.api, PluginSlot.details, book: book.id),
              ),
            ),
          ),
      ],
    );
    return ConstrainedBox(
      constraints: BoxConstraints(
        minHeight: chapters ? MediaQuery.sizeOf(context).height - _room : 0,
      ),
      child: below,
    );
  }
}

class _Dusk extends StatelessWidget {
  const _Dusk();

  @override
  Widget build(BuildContext context) => const DecoratedBox(
    decoration: BoxDecoration(
      gradient: LinearGradient(
        begin: Alignment.bottomCenter,
        end: Alignment.topCenter,
        colors: [Color(0xeb090403), Color(0x73000000), Color(0x73000000)],
        stops: [0, .6, 1],
      ),
    ),
    child: SizedBox.expand(),
  );
}

class _About extends StatefulWidget {
  const _About(this.words, this.details);
  final String words;
  final Details details;

  @override
  State<_About> createState() => _AboutState();
}

class _AboutState extends State<_About> {
  late final String? _earlier = SeriesOrder.before(details);
  late bool _shown = _earlier == null;

  Details get details => widget.details;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final pages = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        text(
          details.book.title,
          46,
          weight: FontWeight.w700,
          tracking: -1.2,
          height: 1.1,
        ),
        if (details.facts(context) case final facts when facts.isNotEmpty) ...[
          gap(12),
          text(facts, 26, color: Tones.of(context).coverCaption),
        ],
        gap(30),
        text(
          _shown ? widget.words : words.libraryGivesAway(_earlier),
          CouchSize.body,
          height: 1.48,
        ),
        if (!_shown) ...[
          gap(30),
          CouchButton(
            words.libraryShowDescription,
            Icons.visibility_outlined,
            () => setState(() => _shown = true),
            first: true,
          ),
        ],
      ],
    );
    return _shown
        ? CouchPages(child: pages)
        : Padding(padding: CouchPages.edges, child: pages);
  }
}
