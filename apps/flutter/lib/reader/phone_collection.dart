import 'package:material_ui/material_ui.dart';

import '../data/browse.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../ui/cover_lift.dart';
import '../ui/riding_title.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'components.dart';
import 'cover_grid.dart';
import 'cover_press.dart';
import 'cover_stage.dart';
import 'front/reading_length.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'shelves.dart';

class AuthorShelves extends StatelessWidget {
  const AuthorShelves(
    this.session,
    this.books,
    this.open,
    this.series, {
    this.compactJackets = false,
    super.key,
  });

  final LibrarySession session;
  final List<CatalogBook> books;
  final BookAction open;
  final ValueChanged<String> series;
  final bool compactJackets;

  @override
  Widget build(BuildContext context) {
    final shelves = <String?, List<CatalogBook>>{};
    for (final book in books) {
      final id = book.series?.trim().isNotEmpty == true ? book.seriesId : null;
      (shelves[id] ??= []).add(book);
    }
    final rows = shelves.entries.toList();
    return SliverList.builder(
      itemCount: rows.length,
      itemBuilder: (context, i) {
        final group = rows[i];
        final id = group.key;
        final title = id == null
            ? context.words.libraryBooks
            : group.value.first.series!;
        return BookShelf(
          session,
          (builtIn: null, title: title, books: group.value, reason: null),
          open,
          key: PageStorageKey(('author', id)),
          linkJackets: true,
          authorShelf: true,
          compactJackets: compactJackets,
          seeAll: id != null
              ? () => series(id)
              : group.value.length <= 3
              ? null
              : () => showBookGrid(
                  context,
                  (_) => title,
                  CoverGrid(session, group.value, open, framed: true),
                ),
        );
      },
    );
  }
}

double phoneStackHeight(double width) => (width * .46).clamp(140.0, 210.0);

bool compactByline(BuildContext context, CollectionDetail group) {
  final title = TextPainter(
    text: TextSpan(
      text: group.name,
      style: type(17, weight: FontWeight.w600),
    ),
    textScaler: MediaQuery.textScalerOf(context),
    textDirection: Directionality.of(context),
    maxLines: 1,
  )..layout(maxWidth: displayOf(context).w - 188);
  final fits = !title.didExceedMaxLines && title.height <= 48;
  title.dispose();
  return fits;
}

class PhoneCollectionHeading extends StatelessWidget {
  const PhoneCollectionHeading(
    this.session,
    this.group,
    this.target,
    this.open,
    this.author, {
    super.key,
  });

  final LibrarySession session;
  final CollectionDetail group;
  final CatalogBook? target;
  final BookAction open;
  final ValueChanged<String> author;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final series = group.type == GroupType.series;
    final total = group.books.length + group.missing.length;
    final count = group.missing.isEmpty
        ? w.libraryBookCount(total, total)
        : w.librarySeriesOwnedOf(group.books.length, total);
    final focus = target ?? group.books.firstOrNull;
    final display = displayOf(context);
    final across =
        display.short && display.w >= 640 ||
        display.sidePanels && MediaQuery.textScalerOf(context).scale(1) <= 1.35;
    final portrait = display.mobile && !display.short;
    final byline = portrait && !series && compactByline(context, group);
    final centered = byline || series && !across;
    final roomy = display.sidePanels && !display.compactTablet && across;
    final edge = display.sidePanels ? display.discoveryEdge : 20.0;
    final alignment = centered ? TextAlign.center : TextAlign.start;
    final metadata = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: [
        if (!byline)
          Semantics(
            header: true,
            child: LargeTitle(
              text(
                group.name,
                roomy
                    ? 28
                    : across
                    ? 28
                    : series
                    ? 28
                    : 34,
                weight: FontWeight.w700,
                tracking: portrait ? -.85 : -.95,
                align: alignment,
              ),
            ),
          ),
        if (group.author case final String writer)
          if (group.authorId case final String id)
            Press(
              writer,
              () => author(id),
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: 4,
                  children: [
                    Flexible(
                      child: text(writer, 20, tracking: -.45, align: alignment),
                    ),
                    const WpGlyph(Icons.chevron_right, size: 16, color: muted),
                  ],
                ),
              ),
            )
          else
            Padding(
              padding: const EdgeInsets.only(top: 6, bottom: 6),
              child: text(writer, 20, align: alignment),
            )
        else if (!byline)
          gap(6),
        text(
          group.read > 0 ? w.librarySeriesOwnedRead(count, group.read) : count,
          17,
          color: Tones.of(context).coverCaption,
          align: alignment,
        ),
      ],
    );
    final continuation = switch (target) {
      final book? => _Continue(session, book, open, series: series),
      null => null,
    };
    return Padding(
      padding: EdgeInsets.fromLTRB(
        edge,
        byline
            ? 0
            : portrait && series
            ? 6
            : across
            ? 8
            : 14,
        edge,
        portrait
            ? (series ? 6 : 18)
            : series
            ? 20
            : 22,
      ),
      child: Column(
        crossAxisAlignment: series || byline
            ? CrossAxisAlignment.center
            : CrossAxisAlignment.start,
        children: [
          if (roomy && series && focus != null)
            Row(
              spacing: 32,
              children: [
                Expanded(
                  flex: 5,
                  child: _Jackets(session, group.books, focus, open),
                ),
                Expanded(
                  flex: 6,
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      metadata,
                      if (continuation != null) ...[gap(18), continuation],
                    ],
                  ),
                ),
              ],
            )
          else if (across)
            Row(
              spacing: 26,
              children: [
                Expanded(child: metadata),
                if (series && focus != null)
                  SizedBox(
                    width: 156,
                    child: _Jackets(session, group.books, focus, open),
                  ),
                Expanded(child: continuation ?? const SizedBox.shrink()),
              ],
            )
          else ...[
            if (series && focus != null) ...[
              _Jackets(session, group.books, focus, open),
              gap(portrait ? 16 : 22),
            ],
            metadata,
          ],
          if (!across && continuation != null) ...[
            gap(portrait ? 14 : 18),
            continuation,
          ],
          if (group.missing.isNotEmpty) ...[
            gap(14),
            text(
              context.words.libraryMissingList(group.missing.join(', ')),
              16,
              align: alignment,
              color: muted,
            ),
          ],
          if (group.summary case final String about when about.isNotEmpty) ...[
            gap(18),
            text(
              about,
              19,
              book: !displayOf(context).mobile,
              height: 1.45,
              phone: PhoneText.body,
            ),
          ],
        ],
      ),
    );
  }
}

class _Jackets extends StatelessWidget {
  const _Jackets(this.session, this.books, this.focus, this.open);
  final LibrarySession session;
  final List<CatalogBook> books;
  final CatalogBook focus;
  final BookAction open;

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    final height = display.short
        ? (display.h * .32).clamp(96.0, 138.0)
        : display.compactTablet
        ? (display.h * .24).clamp(140.0, 164.0)
        : display.sidePanels
        ? 190.0
        : phoneStackHeight(display.w);
    final center = books.indexOf(focus);
    final others = <CatalogBook>[];
    for (var i = 1; i < books.length && others.length < 4; i++) {
      if (center >= i) others.add(books[center - i]);
      if (center + i < books.length) others.add(books[center + i]);
    }
    final side = center == 0 ? 1 : -1;
    final portrait = display.mobile && !display.short;
    final step = portrait ? .42 : .34;
    final spread = portrait ? .66 : .54;
    return SizedBox(
      height: height,
      width: double.infinity,
      child: Stack(
        alignment: Alignment.center,
        clipBehavior: Clip.none,
        children: [
          for (var i = others.take(4).length - 1; i >= 0; i--)
            IgnorePointer(
              child: Transform.translate(
                offset: Offset(
                  (i.isEven ? side : -side) * height * (i < 2 ? step : spread),
                  0,
                ),
                child: BookCover(
                  session,
                  others[i],
                  height * (i < 2 ? .88 : .74),
                  lifted: true,
                  cut: CoverCut.whole,
                ),
              ),
            ),
          CoverPress(
            session,
            focus,
            context.words.libraryDetailsFor(focus.title),
            () => open(focus),
            CoverLift(
              linkedJacket(
                context,
                BookCover(
                  session,
                  focus,
                  height,
                  lifted: true,
                  cut: CoverCut.whole,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Continue extends StatelessWidget {
  const _Continue(this.session, this.book, this.open, {required this.series});
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final bool series;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final reading = book.status == 'reading';
    final label = reading ? w.libraryAuthorReadingNow : w.libraryUpNext;
    final info = [label, if (reading) soFar(context, book)].join(' · ');
    final tone = Tones.of(context);
    final display = displayOf(context);
    if (display.mobile && !display.short) {
      final position = [
        label,
        if (book.volumeNumber case final number? when series)
          w.libraryVolumeNumber(number),
        if (reading) soFar(context, book),
      ].join(' · ');
      final row = Row(
        spacing: 14,
        children: [
          if (!series)
            CoverLift(BookCover(session, book, 88))
          else if (reading && book.share != null)
            SizedBox.square(
              dimension: 30,
              child: CircularProgressIndicator(
                value: (book.percent / 100).clamp(0.0, 1.0),
                color: tone.ink,
                backgroundColor: tone.ink.withValues(alpha: .22),
                strokeWidth: 3,
                strokeCap: StrokeCap.round,
              ),
            )
          else
            const WpGlyph(Icons.menu_book, size: 26),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 2,
              children: [
                text(
                  book.title,
                  series ? 17 : 20,
                  weight: FontWeight.w600,
                  tracking: -.45,
                  lines: 2,
                ),
                text(position, 15, tracking: -.25, color: tone.coverCaption),
              ],
            ),
          ),
          WpGlyph(Icons.chevron_right, size: 17, color: tone.coverCaption),
        ],
      );
      return CoverPress(
        session,
        book,
        '${book.title}, $info',
        () => open(book),
        series
            ? GlassSurface(
                overArtwork: true,
                radius: UiCorner.menu,
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    vertical: 10,
                    horizontal: 20,
                  ),
                  child: row,
                ),
              )
            : row,
        radius: series ? 28 : 10,
        grow: false,
        lifts: !series,
      );
    }
    return CoverPress(
      session,
      book,
      '${book.title}, $info',
      () => open(book),
      Container(
        decoration: BoxDecoration(
          color: AccessScope.opaque(context)
              ? tone.raised
              : tone.ink.withValues(alpha: .10),
          borderRadius: BorderRadius.circular(21),
        ),
        padding: EdgeInsets.fromLTRB(series ? 18 : 11, 11, 14, 11),
        child: Row(
          spacing: 14,
          children: [
            if (!series) CoverLift(BookCover(session, book, 78, lifted: true)),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 4,
                children: [
                  text(info, 15, tracking: -.25, color: tone.coverCaption),
                  text(
                    book.title,
                    20,
                    tracking: -.45,
                    weight: FontWeight.w600,
                    lines: 2,
                  ),
                ],
              ),
            ),
            const WpGlyph(Icons.chevron_right, size: 18, color: muted),
          ],
        ),
      ),
      radius: 21,
      lifts: !series,
    );
  }
}
