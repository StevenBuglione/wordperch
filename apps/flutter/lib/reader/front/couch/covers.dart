import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../domain/cover_title.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../parts.dart';
import '../reading_length.dart';
import '../seated_cover.dart';
import 'hold_hint.dart';
import 'hold_menu.dart';
import 'lit.dart';
import 'look.dart';

class CoverCell extends StatelessWidget {
  const CoverCell({
    required this.cover,
    required this.title,
    required this.height,
    this.over,
    this.note,
    this.share,
    super.key,
  });
  final Widget cover;
  final String title;
  final double height;
  final String? over, note;
  final int? share;

  static double extent(
    BuildContext context,
    double cover, {
    bool over = false,
    bool shares = false,
  }) =>
      cover +
      18 +
      (shares ? 16 : 0) +
      (over ? CouchSize.lines(context, CouchSize.title, 1) : 0) +
      CouchSize.lines(context, CouchSize.title, 2) +
      CouchSize.lines(context, CouchSize.note, 1);

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context);
    return OverflowBox(
      alignment: AlignmentDirectional.topStart,
      maxHeight: double.infinity,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            height: height,
            child: Align(
              alignment: AlignmentDirectional.bottomStart,
              child: cover,
            ),
          ),
          AnimatedContainer(
            duration: motion(context, CouchLook.change.inMilliseconds),
            curve: Curves.easeOutCubic,
            height: up ? 32 : 18,
          ),
          if (share case final percent?) ...[
            PlaceLine(percent, height: 6),
            gap(10),
          ],
          if (over case final line?)
            text(
              line,
              CouchSize.title,
              weight: FontWeight.w600,
              tracking: -.4,
              lines: 1,
            ),
          text(
            up ? title : coverTitle(title),
            over == null ? CouchSize.title : CouchSize.note,
            weight: up || over == null ? FontWeight.w500 : FontWeight.w400,
            tracking: -.3,
            height: 1.22,
            color: over == null || up ? Tones.of(context).ink : quiet(context),
            lines: up ? 4 : 2,
          ),
          if (note case final line?)
            text(line, CouchSize.note, color: quiet(context), lines: 1),
        ],
      ),
    );
  }
}

enum CoverWords { author, time, place }

class BookLane extends StatelessWidget {
  const BookLane(
    this.session,
    this.title,
    this.books,
    this.open, {
    this.why,
    this.says = CoverWords.author,
    this.all,
    this.first = false,
    this.start = 0,
    this.memory,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final String? why;
  final List<CatalogBook> books;
  final BookAction open;
  final CoverWords says;
  final ({String name, VoidCallback run})? all;
  final bool first;
  final int start;
  final Object? memory;

  @override
  Widget build(BuildContext context) {
    final cover = CouchSize.cover;
    final timed = says == CoverWords.time;
    final placed = says == CoverWords.place;
    return CouchBand(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          CouchHeading(title, why: why),
          CouchShelf(
            memory: memory ?? title,
            first: first,
            start: start,
            count: books.length + (all == null ? 0 : 1),
            width: cover.width,
            height: CoverCell.extent(
              context,
              cover.height,
              over: timed,
              shares: placed,
            ),
            name: (i) => i == books.length
                ? '$title, ${all!.name}'
                : bookName(context, books[i], says),
            open: (i) => i == books.length ? all!.run() : open(books[i]),
            hold: (cell, i) => i == books.length
                ? all!.run()
                : showHoldMenu(cell, session, books[i], open),
            cell: (context, i) => i == books.length
                ? AllCell(all!.name)
                : bookCell(context, session, books[i], says, cover),
          ),
        ],
      ),
    );
  }
}

String bookName(BuildContext context, CatalogBook book, CoverWords says) => [
  book.title,
  if (says == CoverWords.place) ?placeStanding(context, book) else ?book.author,
  if (says == CoverWords.time) ?readingLength(context, book),
].join(', ');

Widget bookCell(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  CoverWords says,
  Size cover,
) => HoldHint(
  child: LightsPage(
    session,
    CoverRef.of(book),
    _coverCell(context, session, book, says, cover),
  ),
);

Widget _coverCell(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  CoverWords says,
  Size cover,
) => CoverCell(
  cover: SeatedCover(session, CoverRef.of(book), cover.height, seat: cover),
  height: cover.height,
  title: book.title,
  over: says == CoverWords.time ? readingLength(context, book) : null,
  note: switch (says) {
    CoverWords.author => book.author,
    CoverWords.place => placeStanding(context, book),
    CoverWords.time => null,
  },
  share: says == CoverWords.place ? book.share : null,
);

class AllCell extends StatelessWidget {
  const AllCell(this.name, {this.size = CouchSize.cover, super.key});
  final String name;
  final Size size;

  @override
  Widget build(BuildContext context) => Align(
    alignment: AlignmentDirectional.topStart,
    child: Lifted(
      radius: 14,
      child: LitInk(
        Standing.of(context),
        child: Builder(
          builder: (context) => Container(
            width: size.width,
            height: size.height,
            alignment: Alignment.center,
            padding: const EdgeInsets.all(20),
            decoration: BoxDecoration(
              color: Standing.of(context)
                  ? Tones.of(context).canvas
                  : Tones.of(context).ink.withValues(alpha: .1),
              borderRadius: BorderRadius.circular(14),
            ),
            child: text(
              name,
              CouchSize.body,
              weight: FontWeight.w600,
              align: TextAlign.center,
              lines: 4,
            ),
          ),
        ),
      ),
    ),
  );
}
