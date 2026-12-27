import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../domain/home_rows.dart';
import '../domain/home_shape.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'book_year.dart';
import 'catch_up.dart';
import 'collections/arrange.dart';
import 'collections/shelf_index.dart';
import 'components.dart';
import 'composer/hub.dart' show ChatHub;
import 'cover_grid.dart';
import 'cover_press.dart';
import 'cover_stage.dart';
import 'device_style.dart';
import 'front/couch/home.dart';
import 'front/couch/search.dart' show VisitPassage;
import 'front/couch/unreached.dart';
import 'front/home_page.dart';
import 'home_hero.dart';
import 'i18n/language.dart';
import 'library_notice.dart';
import 'library_session.dart';
import 'looks_again.dart';
import 'on_tv.dart';
import 'page_arrival.dart';
import 'page_top.dart';
import 'plugins/views.dart';
import 'shelf_cover.dart';
import 'shelf_navigation.dart';

typedef BookAction = void Function(CatalogBook book);

class DiscoveryView extends StatelessWidget {
  const DiscoveryView(
    this.session,
    this.details,
    this.read,
    this.library,
    this.notebook,
    this.ask, {
    required this.listen,
    required this.passage,
    required this.visit,
    this.talk,
    this.resume,
    this.listeningBook,
    this.scroll,
    super.key,
  });
  final LibrarySession session;
  final BookAction details, read, listen;
  final VoidCallback library;
  final OpenStudyNote notebook;
  final AskFromBook ask;
  final OpenPassage passage;
  final VisitPassage visit;
  final ChatHub? talk;
  final FocusNode? resume;
  final String? listeningBook;
  final ScrollController? scroll;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (c, _) => Pending(
      session.home,
      (home) => LooksAgain(
        arriving: session.offline ? null : session.arriving,
        shown: home.titles.length,
        look: session.lookAgain,
        child: Builder(
          builder: (context) =>
              Arrived(library: true, child: _shelves(context, home)),
        ),
      ),
      retry: session.refresh,
      waiting: HomeStatus(session),
      failure: (e) => Arrived(
        child: session.api.isDisplay && CouchFailure.silent(e)
            ? Unreached(session.api, session.refresh)
            : e is ApiFailure && (e.libraryRejected || e.unavailable)
            ? HomeStatus(session, failed: true, reconnect: e.libraryRejected)
            : Notice(humanError(e), retry: session.refresh),
      ),
    ),
  );

  Widget _shelves(BuildContext context, Discovery home) {
    final d = displayOf(context), book = home.featured;
    final portrait = d.mobile;
    final style = StyleScope.of(context)?.settings;
    final chosen = style?.homeRows ?? HomeRows.read(null);
    final rows = chosen.arranged(phone: portrait);
    Future<void> refresh() async {
      session.refresh();
      await session.home.then((_) {}, onError: (_) {});
    }

    if (portrait) {
      style?.rememberHome(
        HomeShape(
          book: book != null,
          catchUp: false,
          shelves: home.groups.length,
        ),
      );
      return FrontHome(
        session,
        home,
        rows: rows,
        details: details,
        read: read,
        listen: listen,
        library: library,
        passage: passage,
        talk: talk,
        refresh: refresh,
        scroll: scroll,
      );
    }
    if (d.couch) {
      return CouchHome(
        session,
        home,
        rows: chosen.arranged(phone: true),
        details: details,
        read: read,
        listen: listen,
        library: library,
        passage: passage,
        visit: visit,
      );
    }
    if (!home.hasBooks) return HomeStatus(session, home: home);
    return ReachTop(
      (context, status) => RefreshIndicator(
        edgeOffset: status,
        onRefresh: refresh,
        child: ListView(
          key: const PageStorageKey('discovery'),
          controller: scroll,
          physics: const AlwaysScrollableScrollPhysics(),
          children: [
            if (status > 0) SizedBox(height: status),
            if (d.mobile && d.short) const PhoneHomeTitle(),
            if (home.offline)
              ListTile(
                leading: const WpGlyph(Icons.cloud_off),
                title: Text(context.words.clientLibraryOffline),
              ),
            if (book != null)
              HomeHero(
                session,
                book,
                () => details(book),
                home.canRead ? () => read(book) : null,
                listen: home.canRead ? () => listen(book) : null,
                passage: home.passage,
                source: home.passageChapter,
                resume: resume,
                docked:
                    d.readerChrome &&
                    listeningBook == book.id &&
                    MediaQuery.viewInsetsOf(context).bottom == 0,
              )
            else
              Padding(
                padding: EdgeInsets.fromLTRB(d.inset, 28, d.inset, 16),
                child: text(
                  context.words.clientYourLibrary,
                  d.couch ? 54 : 34,
                  label: true,
                  phone: PhoneText.page,
                ),
              ),
            if (!session.api.isDisplay && !d.mobile) OnTv(session),
            for (final group in rows.layout)
              if (group == 'catchup' && book != null && !session.offline)
                CatchUp(
                  session,
                  home,
                  book,
                  notebook,
                  ask,
                  key: ValueKey(('catchup', book.id)),
                )
              else if (group == 'personal' && !session.offline)
                FutureBuilder(
                  key: const ValueKey('personal'),
                  future: session.personal(StyleScope.pace(context).wpm),
                  builder: (context, snapshot) => Column(
                    children: [
                      if (snapshot.hasData)
                        for (final item in snapshot.data!.entries)
                          BookShelf(
                            session,
                            item.value,
                            details,
                            key: ValueKey(item.key),
                            seeAll: d.couch
                                ? null
                                : () => openShelf(
                                    context,
                                    session,
                                    details,
                                    item.key,
                                    item.value.title,
                                  ),
                          ),
                    ],
                  ),
                )
              else
                for (final (index, row)
                    in (home.groups[group] ?? const <BookRow>[]).indexed)
                  BookShelf(
                    session,
                    row,
                    details,
                    key: ValueKey((group, index)),
                    upNext: group == 'upnext',
                    linkJackets:
                        (d.readerChrome && !d.short) && row.builtIn == 'also',
                    seeAll: group == 'recent' && !d.couch
                        ? library
                        : (d.readerChrome && !d.short) && row.builtIn == 'also'
                        ? () => showBookGrid(
                            context,
                            context.words.libraryContinueReadingHeading,
                            CoverGrid(
                              session,
                              row.books,
                              details,
                              framed: true,
                            ),
                          )
                        : null,
                  ),
            if (d.couch && !session.offline)
              PluginSurface(PluginViews(session.api, PluginSlot.home)),
            gap(d.mobile ? 148 : 108),
          ],
        ),
      ),
    );
  }
}

class BookShelf extends StatefulWidget {
  const BookShelf(
    this.session,
    this.row,
    this.open, {
    super.key,
    this.upNext = false,
    this.flush = false,
    this.searchInset,
    this.linkJackets = false,
    this.authorShelf = false,
    this.compactJackets = false,
    this.seeAll,
    this.seriesBook,
    this.doubleRow = false,
    this.fromEdge = false,
  });
  final bool fromEdge, upNext, flush, linkJackets, authorShelf;
  final double? searchInset;
  final VoidCallback? seeAll;
  final String? seriesBook;
  final bool doubleRow, compactJackets;
  final LibrarySession session;
  final BookRow row;
  final BookAction open;
  @override
  State<BookShelf> createState() => _BookShelf();
}

class _BookShelf extends State<BookShelf> {
  ScrollController? _controller;

  double _startingOffset(
    double width,
    double edge,
    double viewport,
    double gap,
  ) {
    final current = widget.seriesBook;
    if (current == null) return 0;
    final books = widget.row.books;
    final index = books.indexWhere((b) => b.id == current);
    final stride = width + gap;
    final extent = edge * 2 + books.length * stride - gap - viewport;
    if (index <= 0 || extent <= 0) return 0;
    final middle = edge + index * stride - (viewport - width) / 2;
    final from = widget.fromEdge ? (middle / stride).floor() * stride : middle;
    return from.clamp(0.0, extent);
  }

  @override
  void dispose() {
    _controller?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), row = widget.row;
    final search = widget.searchInset != null;
    final headingLink =
        d.readerChrome &&
        (!d.short || widget.seriesBook == null) &&
        !widget.upNext;
    final phone = d.mobile && !d.short;
    final compact =
        phone &&
        widget.authorShelf &&
        (widget.compactJackets || row.books.length > 2);
    final height = widget.authorShelf && d.sidePanels
        ? (d.h * .30).clamp(168.0, 204.0)
        : compact
        ? (d.w * .273).clamp(99, 134) / .675
        : widget.authorShelf && row.books.length > 2
        ? (d.w * .286).clamp(96, 152) / .675
        : search && !d.short
        ? (d.w * .368).clamp(114, 170) / .675
        : d.shelfHeight;
    final edge = widget.searchInset ?? (widget.flush ? 0.0 : d.discoveryEdge);
    final gapWidth = d.couch
        ? 26.0
        : phone
        ? 14.0
        : 16.0;
    final scroll = _controller ??= ScrollController(
      initialScrollOffset: phone
          ? _startingOffset(height * .675, edge, d.w, gapWidth)
          : 0,
    );
    final scale = MediaQuery.textScalerOf(context);
    final labelSize = d.couch
        ? 23.0
        : compact
        ? onPhone(context, 15, 16)
        : phone || d.panelLayout
        ? 17.0
        : 15.0;
    final caption = widget.seriesBook != null
        ? 0.0
        : scale.scale(labelSize) * 2.85 + 12;
    String? bylineFor(CatalogBook book) {
      if (!widget.authorShelf) return book.author;
      final year = firstYear(context, book);
      final number = book.volumeNumber;
      if (book.series == null || number == null) return year;
      final volume = context.words.libraryVolumeNumber(number);
      if (year == null) return volume;
      final caption = '$volume · $year';
      if (!compact) return caption;
      final label = TextPainter(
        text: TextSpan(
          text: caption,
          style: type(onPhone(context, 13, 14), tracking: -.2),
        ),
        textDirection: Directionality.of(context),
        textScaler: scale,
        maxLines: 1,
      )..layout(maxWidth: height * .675);
      final fits = !label.didExceedMaxLines;
      label.dispose();
      return fits ? caption : volume;
    }

    Widget tile(BuildContext c, int i) {
      final book = row.books[i];
      final byline = bylineFor(book);
      if (widget.seriesBook != null) {
        final selected = widget.seriesBook == book.id;
        final child = VolumeCover(
          widget.session,
          book,
          height,
          book.volumeNumber ?? '${i + 1}',
          selected: selected,
          fromEdge: widget.fromEdge,
        );
        return Align(
          alignment: AlignmentDirectional.topStart,
          widthFactor: 1,
          child: Semantics(
            selected: selected,
            child: selected
                ? child
                : CoverPress(
                    widget.session,
                    book,
                    book.title,
                    () => widget.open(book),
                    child,
                  ),
          ),
        );
      }
      return CoverPress(
        widget.session,
        book,
        book.title,
        () => widget.open(book),
        SizedBox(
          width: height * .675,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              ShelfCover(
                widget.session,
                book,
                height,
                linked: widget.linkJackets,
                progress: book.share != null && row.builtIn == 'also',
              ),
              gap(8),
              text(
                book.title,
                labelSize,
                weight: phone || d.panelLayout
                    ? FontWeight.w400
                    : FontWeight.w600,
                lines: 1,
                tracking: -.25,
              ),
              if (byline != null && byline.isNotEmpty)
                text(
                  byline,
                  widget.authorShelf ? 14 : labelSize - 1,
                  phone: widget.authorShelf ? PhoneText.note : PhoneText.second,
                  tracking: widget.authorShelf ? -.2 : 0,
                  color: muted,
                  lines: 1,
                ),
            ],
          ),
        ),
      );
    }

    final two = widget.doubleRow && phone && row.books.length > 4;
    final pad = EdgeInsets.fromLTRB(
      edge,
      (phone || d.browserTools) && headingLink && widget.seeAll != null
          ? 6
          : 15,
      edge,
      31,
    );
    final step = height + caption;
    final position = PageStorageKey((
      'book-shelf',
      widget.key,
      row.builtIn ?? row.title,
      widget.seriesBook,
      search,
    ));
    final books = SizedBox(
      height: two ? step * 2 + 60 : step + 46,
      child: two
          ? GridView.builder(
              key: position,
              controller: scroll,
              padding: pad,
              scrollDirection: Axis.horizontal,
              gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                crossAxisCount: 2,
                crossAxisSpacing: 20,
                mainAxisSpacing: 14,
                mainAxisExtent: height * .675,
              ),
              itemCount: row.books.length,
              itemBuilder: tile,
            )
          : ListView.separated(
              key: position,
              padding: pad,
              controller: scroll,
              scrollDirection: Axis.horizontal,
              itemCount: row.books.length,
              separatorBuilder: (_, _) => gap(gapWidth),
              itemBuilder: tile,
            ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: EdgeInsets.symmetric(horizontal: edge),
          child: Row(
            children: [
              Expanded(
                child: _ShelfHeading(
                  row,
                  headingLink ? widget.seeAll : null,
                  editorial: widget.authorShelf && phone,
                ),
              ),
              if (!headingLink && widget.seeAll != null)
                TextButton(
                  onPressed: widget.seeAll,
                  child: Text(
                    widget.seriesBook == null
                        ? context.words.libraryHomeSeeAll
                        : context.words.librarySeeSeries,
                  ),
                ),
              if (widget.upNext)
                TextButton(
                  onPressed: () => showPage<void>(
                    context,
                    Arrange(widget.session, upNext: true),
                    location: const ReaderLocation([
                      'shelf',
                      'upnext',
                    ], 'Up next'),
                  ),
                  child: Text(context.words.libraryHomeEdit),
                ),
              if (row.reason?.isNotEmpty == true)
                circle(
                  context.words.clientWhyThisRow,
                  Icons.info_outline,
                  () => showPanel<void>(context, Text(row.reason!)),
                  flat: true,
                ),
            ],
          ),
        ),
        if (d.browserTools)
          ShelfNavigation(
            controller: scroll,
            center: pad.top + height / 2,
            child: books,
          )
        else
          books,
      ],
    );
  }
}

class _ShelfHeading extends StatelessWidget {
  const _ShelfHeading(this.row, this.open, {this.editorial = false});
  final bool editorial;
  final BookRow row;
  final VoidCallback? open;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final d = displayOf(context);
    final label = switch (row.builtIn) {
      'recent' =>
        d.readerChrome ? w.libraryRecentlyAddedHeading : w.libraryRecentlyAdded,
      'also' =>
        d.readerChrome
            ? w.libraryContinueReadingHeading
            : w.libraryContinueReading,
      'upnext' => w.libraryUpNext,
      _ => row.title,
    };
    final heading = text(
      label,
      d.couch
          ? 32
          : d.mobile && d.short
          ? 20
          : onPhone(context, 22, 25),
      bold: true,
      book: editorial && !d.mobile,
      tracking: d.mobile || !editorial && d.readerChrome ? -.6 : 0,
    );
    if (open == null) return heading;
    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: Press(
        '$label, ${row.builtIn == 'recent' ? w.libraryBrowseLibrary : w.libraryHomeSeeAll}',
        open!,
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 4,
            children: [
              Flexible(child: heading),
              WpGlyph(
                Icons.chevron_right,
                size: 19,
                color: Tones.of(context).secondary,
              ),
            ],
          ),
        ),
        radius: onPhone(context, UiCorner.cell, 10),
        grow: false,
      ),
    );
  }
}
