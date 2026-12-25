import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../library_session.dart';
import '../group_parts.dart';
import '../library_sections.dart' show seriesStanding;
import '../parts.dart';
import '../seated_cover.dart';
import 'covers.dart';
import 'look.dart';

abstract final class PileSize {
  static const wide = 296.0, tall = 264.0;

  static double extent(BuildContext context, {bool line = false}) =>
      tall +
      20 +
      CouchSize.lines(context, CouchSize.title, 2) +
      CouchSize.lines(context, CouchSize.note, 1) +
      (line ? 20 : 0);
}

class PileCell extends StatelessWidget {
  const PileCell(
    this.session,
    this.name,
    this.standing,
    this.books, {
    this.line,
    super.key,
  });
  final LibrarySession session;
  final String name;
  final String? standing;
  final List<CoverRef> books;
  final List<(VolumeState, int)>? line;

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
            height: PileSize.tall,
            child: Align(
              alignment: AlignmentDirectional.bottomStart,
              child: books.isEmpty
                  ? _Nameless(name)
                  : CoverPile(session, books, PileSize.tall, step: 22),
            ),
          ),
          AnimatedContainer(
            duration: motion(context, CouchLook.change.inMilliseconds),
            height: up ? 32 : 20,
          ),
          text(
            name,
            CouchSize.title,
            weight: up ? FontWeight.w600 : FontWeight.w500,
            tracking: -.3,
            height: 1.22,
            lines: up ? 3 : 2,
          ),
          if (standing case final said?)
            text(said, CouchSize.note, color: quiet(context), lines: 1),
          if (line case final parts?) ...[gap(10), OrderLine(parts, height: 6)],
        ],
      ),
    );
  }
}

class _Nameless extends StatelessWidget {
  const _Nameless(this.name);
  final String name;

  @override
  Widget build(BuildContext context) => Lifted(
    radius: UiCorner.group,
    child: Container(
      width: PileSize.wide - 24,
      height: PileSize.tall - 48,
      alignment: Alignment.center,
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(
        color: Color.alphaBlend(
          Tones.of(context).ink.withValues(alpha: .1),
          Tones.of(context).canvas,
        ),
        borderRadius: BorderRadius.circular(UiCorner.group),
      ),
      child: text(
        name,
        CouchSize.body,
        weight: FontWeight.w600,
        align: TextAlign.center,
        lines: 3,
      ),
    ),
  );
}

typedef Pile = ({
  String name,
  String? standing,
  List<CoverRef> books,
  List<(VolumeState, int)>? line,
  VoidCallback open,
});

Pile groupPile(
  BuildContext context,
  CollectionRef one,
  ValueChanged<CollectionRef> open,
) => (
  name: one.name,
  standing: one.type == GroupType.series
      ? seriesStanding(context, one)
      : one.count == null
      ? null
      : bookCount(context, one.count!),
  books: one.covers,
  line: null,
  open: () => open(one),
);

class PileLane extends StatelessWidget {
  const PileLane(
    this.session,
    this.title,
    this.piles, {
    this.why,
    this.all,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final String? why;
  final List<Pile> piles;
  final ({String name, VoidCallback run})? all;

  @override
  Widget build(BuildContext context) => CouchBand(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        CouchHeading(title, why: why),
        CouchShelf(
          memory: ('piles', title),
          count: piles.length + (all == null ? 0 : 1),
          width: PileSize.wide,
          height: PileSize.extent(
            context,
            line: piles.any((pile) => pile.line != null),
          ),
          name: (i) => i == piles.length
              ? '$title, ${all!.name}'
              : [piles[i].name, ?piles[i].standing].join(', '),
          open: (i) => i == piles.length ? all!.run() : piles[i].open(),
          cell: (context, i) => i == piles.length
              ? AllCell(
                  all!.name,
                  size: const Size(PileSize.wide - 40, PileSize.tall),
                )
              : PileCell(
                  session,
                  piles[i].name,
                  piles[i].standing,
                  piles[i].books,
                  line: piles[i].line,
                ),
        ),
      ],
    ),
  );
}
