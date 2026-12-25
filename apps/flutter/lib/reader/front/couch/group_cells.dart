import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../library_session.dart';
import '../authors_list.dart' show WriterRow;
import '../group_parts.dart';
import '../library_sections.dart' show seriesStanding;
import '../parts.dart';
import '../portrait.dart';
import '../seated_cover.dart';
import 'covers.dart';
import 'lit.dart';
import 'look.dart';

abstract final class PileSize {
  static const wide = 240.0, tall = 264.0;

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
    final cell = _cell(context, Standing.of(context));
    return books.isEmpty ? cell : LightsPage(session, books.first, cell);
  }

  Widget _cell(BuildContext context, bool up) {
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

String pileName(Pile pile) => [pile.name, ?pile.standing].join(', ');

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
    this.first = false,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final String? why;
  final List<Pile> piles;
  final ({String name, VoidCallback run})? all;
  final bool first;

  @override
  Widget build(BuildContext context) => CouchBand(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        CouchHeading(title, why: why),
        CouchShelf(
          first: first,
          memory: ('piles', title),
          count: piles.length + (all == null ? 0 : 1),
          width: PileSize.wide,
          height: PileSize.extent(
            context,
            line: piles.any((pile) => pile.line != null),
          ),
          name: (i) =>
              i == piles.length ? '$title, ${all!.name}' : pileName(piles[i]),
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

abstract final class AuthorSize {
  static const wide = 310.0, tall = 250.0;

  static double extent(BuildContext context) =>
      tall + 20 + CouchSize.lines(context, CouchSize.note, 1);
}

class AuthorCell extends StatelessWidget {
  const AuthorCell(this.session, this.author, {super.key});
  final LibrarySession session;
  final CollectionRef author;

  static String said(BuildContext context, CollectionRef author) =>
      [author.name, WriterRow.standing(context, author)].join(', ');

  @override
  Widget build(BuildContext context) {
    final cell = _cell(context, Standing.of(context));
    return author.covers.isEmpty
        ? cell
        : LightsPage(session, author.covers.first, cell);
  }

  Widget _cell(BuildContext context, bool up) {
    return OverflowBox(
      alignment: AlignmentDirectional.topStart,
      maxHeight: double.infinity,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Lifted(
            radius: UiCorner.sheet,
            by: 1.05,
            child: Container(
              height: AuthorSize.tall,
              clipBehavior: Clip.antiAlias,
              decoration: BoxDecoration(
                color: Tones.of(context).ink.withValues(alpha: up ? .24 : .1),
                borderRadius: BorderRadius.circular(UiCorner.sheet),
              ),
              child: switch (author.portrait) {
                final version? => _pictured(context, version),
                null => _written(context),
              },
            ),
          ),
          AnimatedContainer(
            duration: motion(context, CouchLook.change.inMilliseconds),
            height: up ? 28 : 18,
          ),
          text(
            WriterRow.standing(context, author),
            CouchSize.note,
            color: quiet(context),
            lines: up ? 2 : 1,
          ),
        ],
      ),
    );
  }

  Widget _name(BuildContext context, {Color? color}) => Text(
    author.name,
    maxLines: 3,
    overflow: TextOverflow.ellipsis,
    style: type(
      33,
      weight: FontWeight.w700,
      tracking: -.9,
      height: 1.12,
      color: color ?? Tones.of(context).ink,
    ),
  );

  Widget _written(BuildContext context) => Stack(
    children: [
      Padding(
        padding: const EdgeInsets.fromLTRB(26, 22, 22, 0),
        child: SizedBox(width: double.infinity, child: _name(context)),
      ),
      PositionedDirectional(
        end: 22,
        bottom: 20,
        child: Standing(
          false,
          child: CoverPile(session, author.covers, 116, step: 18),
        ),
      ),
    ],
  );

  Widget _pictured(BuildContext context, String version) =>
      ValueListenableBuilder(
        valueListenable: Portraits.of(session).watch(author.id, version),
        builder: (context, picture, _) => switch (picture) {
          PortraitPicture(settled: true, image: null) => _written(context),
          PortraitPicture(:final image) => Stack(
            fit: StackFit.expand,
            children: [
              if (image != null)
                PortraitImage(
                  ResizeImage(
                    image,
                    width: AuthorSize.wide.ceil(),
                    policy: ResizeImagePolicy.fit,
                  ),
                  const Alignment(0, -.6),
                ),
              const DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [Color(0x00000000), Color(0xc4000000)],
                    stops: [.4, 1],
                  ),
                ),
              ),
              PositionedDirectional(
                start: 26,
                end: 22,
                bottom: 20,
                child: _name(context, color: Colors.white),
              ),
            ],
          ),
        },
      );
}

class AuthorLane extends StatelessWidget {
  const AuthorLane(
    this.session,
    this.title,
    this.authors,
    this.open, {
    this.all,
    this.first = false,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final List<CollectionRef> authors;
  final ValueChanged<CollectionRef> open;
  final ({String name, VoidCallback run})? all;
  final bool first;

  @override
  Widget build(BuildContext context) => CouchBand(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        CouchHeading(title),
        CouchShelf(
          first: first,
          memory: ('authors', title),
          count: authors.length + (all == null ? 0 : 1),
          width: AuthorSize.wide,
          height: AuthorSize.extent(context),
          name: (i) => i == authors.length
              ? '$title, ${all!.name}'
              : AuthorCell.said(context, authors[i]),
          open: (i) => i == authors.length ? all!.run() : open(authors[i]),
          cell: (context, i) => i == authors.length
              ? AllCell(
                  all!.name,
                  size: const Size(AuthorSize.wide, AuthorSize.tall),
                )
              : AuthorCell(session, authors[i]),
        ),
      ],
    ),
  );
}
