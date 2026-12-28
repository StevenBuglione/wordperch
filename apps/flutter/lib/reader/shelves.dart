import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../domain/home_rows.dart';
import '../domain/home_shape.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'composer/hub.dart' show ChatHub;
import 'cover_press.dart';
import 'cover_stage.dart';
import 'device_style.dart';
import 'front/couch/home.dart';
import 'front/couch/search.dart' show VisitPassage;
import 'front/couch/unreached.dart';
import 'front/home_page.dart';
import 'i18n/language.dart';
import 'library_notice.dart';
import 'library_session.dart';
import 'looks_again.dart';
import 'page_arrival.dart';
import 'shelf_cover.dart';

typedef BookAction = void Function(CatalogBook book);

class DiscoveryView extends StatelessWidget {
  const DiscoveryView(
    this.session,
    this.details,
    this.read,
    this.library, {
    required this.listen,
    required this.passage,
    required this.visit,
    required this.goOn,
    this.talk,
    this.scroll,
    super.key,
  });
  final LibrarySession session;
  final BookAction details, read, listen, goOn;
  final VoidCallback library;
  final OpenPassage passage;
  final VisitPassage visit;
  final ChatHub? talk;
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
            : e is ApiFailure && (_refused(e) || e.unavailable)
            ? HomeStatus(session, failed: true, reconnect: _refused(e))
            : Notice(humanError(e), retry: session.refresh),
      ),
    ),
  );

  bool _refused(ApiFailure failure) =>
      failure.libraryRejected ||
      failure.code == 'no_library' && session.reader.libraryAvailable;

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
    return CouchHome(
      session,
      home,
      rows: chosen.arranged(phone: true),
      details: details,
      read: read,
      listen: listen,
      goOn: goOn,
      library: library,
      passage: passage,
      visit: visit,
    );
  }
}

class BookShelf extends StatefulWidget {
  const BookShelf(
    this.session,
    this.row,
    this.open, {
    super.key,
    this.flush = false,
    this.searchInset,
    this.linkJackets = false,
    this.seeAll,
    this.seriesBook,
    this.doubleRow = false,
    this.fromEdge = false,
  });
  final bool fromEdge, flush, linkJackets;
  final double? searchInset;
  final VoidCallback? seeAll;
  final String? seriesBook;
  final bool doubleRow;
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

  int? _placeOf(Key key) {
    final place = widget.row.books.indexWhere(
      (book) => ValueKey(book.id) == key,
    );
    return place < 0 ? null : place;
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), row = widget.row;
    final search = widget.searchInset != null;
    final headingLink = d.mobile && (!d.short || widget.seriesBook == null);
    final phone = d.mobile && !d.short;
    final height = search && !d.short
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
        : phone
        ? 17.0
        : 15.0;
    final caption = widget.seriesBook != null
        ? 0.0
        : scale.scale(labelSize) * 2.85 + 12;
    Widget tile(BuildContext c, int i) {
      final book = row.books[i];
      final byline = book.author;
      if (widget.seriesBook != null) {
        final selected = widget.seriesBook == book.id;
        final child = VolumeCover(
          widget.session,
          book,
          height,
          row.books.numberAt(i),
          selected: selected,
          fromEdge: widget.fromEdge,
        );
        return Align(
          key: ValueKey(book.id),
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
        key: ValueKey(book.id),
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
                weight: phone ? FontWeight.w400 : FontWeight.w600,
                lines: 1,
                tracking: -.25,
              ),
              if (byline != null && byline.isNotEmpty)
                text(
                  byline,
                  labelSize - 1,
                  phone: PhoneText.second,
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
      phone && headingLink && widget.seeAll != null ? 6 : 15,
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
              findChildIndexCallback: _placeOf,
              itemBuilder: tile,
            )
          : ListView.separated(
              key: position,
              padding: pad,
              controller: scroll,
              scrollDirection: Axis.horizontal,
              itemCount: row.books.length,
              findItemIndexCallback: _placeOf,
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
                child: _ShelfHeading(row, headingLink ? widget.seeAll : null),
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
        books,
      ],
    );
  }
}

class _ShelfHeading extends StatelessWidget {
  const _ShelfHeading(this.row, this.open);
  final BookRow row;
  final VoidCallback? open;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final d = displayOf(context);
    final label = switch (row.builtIn) {
      'recent' =>
        d.mobile ? w.libraryRecentlyAddedHeading : w.libraryRecentlyAdded,
      'also' =>
        d.mobile ? w.libraryContinueReadingHeading : w.libraryContinueReading,
      'upnext' => w.libraryUpNext,
      _ => row.title,
    };
    final heading = text(
      label,
      d.couch
          ? 32
          : d.short
          ? 20
          : onPhone(context, 22, 25),
      bold: true,
      tracking: d.mobile ? -.6 : 0,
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
