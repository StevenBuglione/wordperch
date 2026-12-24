import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../domain/home_rows.dart';
import '../domain/home_shape.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'catch_up.dart';
import 'collections/arrange.dart';
import 'collections/shelf_index.dart';
import 'components.dart';
import 'cover_grid.dart';
import 'cover_press.dart';
import 'cover_stage.dart';
import 'device_style.dart';
import 'home_hero.dart';
import 'i18n/language.dart';
import 'library_notice.dart';
import 'library_session.dart';
import 'on_tv.dart';
import 'page_arrival.dart';
import 'page_top.dart';
import 'phone_chrome.dart';
import 'plugins/views.dart';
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
  final FocusNode? resume;
  final String? listeningBook;
  final ScrollController? scroll;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (c, _) => Pending(
      session.home,
      (home) {
        final d = displayOf(context), book = home.featured;
        final portrait = d.mobile && !d.short;
        final rows =
            (StyleScope.of(context)?.settings.homeRows ?? HomeRows.read(null))
                .arranged(phone: portrait);
        if (!home.hasBooks) {
          StyleScope.of(context)?.settings.rememberHome(
            const HomeShape(book: false, catchUp: false, shelves: 0),
          );
          return Arrived(library: true, child: HomeStatus(session, home: home));
        }
        final style = StyleScope.of(context);
        if (portrait && style != null) {
          style.settings.rememberHome(
            HomeShape(
              book: book != null,
              catchUp: rows.layout.contains('catchup'),
              shelves: [
                for (final group in rows.layout) ...?home.groups[group],
              ].length,
            ),
          );
        }
        return Arrived(
          library: true,
          child: ReachTop(
            heading: d.mobile && !d.short ? const PhoneHomeTitle() : null,
            (context, status) => RefreshIndicator(
              edgeOffset: status,
              onRefresh: () async {
                session.refresh();
                try {
                  await session.home;
                } on ApiFailure catch (_) {}
              },
              child: ListView(
                key: const PageStorageKey('discovery'),
                controller: scroll,
                clipBehavior: portrait ? Clip.none : Clip.hardEdge,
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
                        book: true,
                        phone: PhoneText.page,
                      ),
                    ),
                  if (!session.api.isDisplay) OnTv(session),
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
                              (d.readerChrome && !d.short) &&
                              row.builtIn == 'also',
                          seeAll: group == 'recent' && !d.couch
                              ? library
                              : (d.readerChrome && !d.short) &&
                                    row.builtIn == 'also'
                              ? () => showBookGrid(
                                  context,
                                  context.words.libraryContinueReadingHeading,
                                  CoverGrid(session, row.books, details),
                                )
                              : null,
                        ),
                  if (d.couch && !session.offline)
                    PluginSurface(PluginViews(session.api, PluginSlot.home)),
                  gap(
                    portrait
                        ? PhoneChrome.clearanceOf(context) + 20
                        : d.mobile
                        ? 148
                        : 108,
                  ),
                ],
              ),
            ),
          ),
        );
      },
      retry: session.refresh,
      waiting: HomeStatus(session),
      failure: (e) => Arrived(
        child: e is ApiFailure && (e.libraryRejected || e.unavailable)
            ? HomeStatus(session, failed: true, reconnect: e.libraryRejected)
            : Notice(humanError(e), retry: session.refresh),
      ),
    ),
  );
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
  });
  final bool upNext, flush, linkJackets, authorShelf;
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
    return (edge + index * stride - (viewport - width) / 2).clamp(0.0, extent);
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
      final year = book.year?.toString();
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
        final child = Stack(
          children: [
            BookCover(widget.session, book, height, dimmed: selected),
            Positioned(
              left: 6,
              bottom: 6,
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
                decoration: pane(fill: Colors.black87),
                child: Text(
                  book.volumeNumber ?? '${i + 1}',
                  style: type(d.couch ? 24 : onPhone(context, 13, 14)),
                ),
              ),
            ),
          ],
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
              Stack(
                children: [
                  if (widget.linkJackets)
                    linkedJacket(
                      context,
                      BookCover(widget.session, book, height),
                    )
                  else
                    BookCover(widget.session, book, height),
                  if (book.percent > 0 && row.builtIn == 'also')
                    Positioned(
                      left: phone ? 9 : 0,
                      right: phone ? 9 : 0,
                      bottom: phone ? 9 : 0,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          borderRadius: BorderRadius.circular(4),
                          boxShadow: phone
                              ? const [
                                  BoxShadow(
                                    color: Colors.black45,
                                    blurRadius: 6,
                                  ),
                                ]
                              : null,
                        ),
                        child: LinearProgressIndicator(
                          value: (book.percent / 100).clamp(0.0, 1.0),
                          backgroundColor: Colors.black54,
                          color: Colors.white,
                          borderRadius: phone ? BorderRadius.circular(4) : null,
                        ),
                      ),
                    ),
                ],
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
