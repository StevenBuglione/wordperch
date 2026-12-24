import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import 'books.dart';
import 'group_parts.dart';
import 'groups.dart';
import 'jackets.dart';
import 'pieces.dart';

class ShelfTiles extends StatelessWidget {
  const ShelfTiles({super.key});

  static const _tiles = [
    _Tile('Reading', '3', [riverGate, room, dracula]),
    _Tile('Unread', '131', [blueRoom, thinAir, innocence]),
    _Tile('Finished', '80', [lastLight, orchard, gatsby]),
    _Tile('On this phone', '12', [velvet, tides, callWild]),
  ];

  @override
  Widget build(BuildContext context) => const TilePairs(_tiles);
}

class _Tile extends StatelessWidget {
  const _Tile(this.name, this.count, this.books);
  final String name, count;
  final List<FrontBook> books;

  @override
  Widget build(BuildContext context) => Panel(
    name: '$name, $count books',
    radius: 20,
    padding: const EdgeInsets.fromLTRB(15, 13, 13, 13),
    child: SizedBox(
      height: tileHeight(context, 92),
      width: double.infinity,
      child: Stack(
        children: [
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(name, 17, weight: FontWeight.w600, tracking: -.4),
              text(count, 17, color: quiet(context), tracking: -.3),
            ],
          ),
          PositionedDirectional(
            end: 0,
            bottom: 0,
            child: CoverPile(books, 66, step: 11),
          ),
        ],
      ),
    ),
  );
}

class StackOpener extends InheritedWidget {
  const StackOpener({required this.open, required super.child, super.key});
  final ValueChanged<FrontSeries> open;

  static ValueChanged<FrontSeries>? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<StackOpener>()?.open;

  @override
  bool updateShouldNotify(StackOpener old) => old.open != open;
}

class SeriesPiles extends StatelessWidget {
  const SeriesPiles({super.key});

  static final _all = [...openSeries, brassHour];

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      const Heading('Series', more: true),
      SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        clipBehavior: Clip.none,
        padding: const EdgeInsets.symmetric(horizontal: pageEdge),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          spacing: 20,
          children: [
            for (final series in _all)
              Press(
                series.name,
                () => StackOpener.of(context)?.call(series),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    CoverPile(series.front, 156, step: 12, flight: series.name),
                    gap(11),
                    SizedBox(
                      width: 152,
                      child: text(series.name, 15, lines: 1, tracking: -.2),
                    ),
                    text(
                      series.begun
                          ? '${series.read} of ${series.books.length} finished'
                          : plural(series.books.length, 'book'),
                      13,
                      color: quiet(context),
                    ),
                  ],
                ),
                radius: 8,
              ),
          ],
        ),
      ),
    ],
  );
}

class CollectionRows extends StatelessWidget {
  const CollectionRows({super.key});

  @override
  Widget build(BuildContext context) => const Column(
    children: [
      Heading('Collections', more: true),
      _NameRow('Book club', '9', [innocence, pride]),
      _NameRow('Read to the children', '14', [callWild, lemon]),
      _NameRow('Loved', '23', [lighthouse, gatsby], last: true),
    ],
  );
}

class AuthorRows extends StatelessWidget {
  const AuthorRows({super.key});

  @override
  Widget build(BuildContext context) => const Column(
    children: [
      Heading('Authors', more: true),
      _NameRow('Mae Linden', '8', [riverGate, lastLight], book: true),
      _NameRow('Ada Wren', '3', [nightOrchard, orchard], book: true),
      _NameRow('Cal West', '3', [tides, fieldBook], book: true, last: true),
    ],
  );
}

class _NameRow extends StatelessWidget {
  const _NameRow(
    this.name,
    this.count,
    this.books, {
    this.last = false,
    this.book = false,
  });
  final String name, count;
  final List<FrontBook> books;
  final bool last, book;

  @override
  Widget build(BuildContext context) => Press(
    '$name, $count books',
    () {},
    Container(
      margin: const EdgeInsets.symmetric(horizontal: pageEdge),
      constraints: const BoxConstraints(minHeight: 62),
      decoration: BoxDecoration(
        border: last
            ? null
            : Border(
                bottom: BorderSide(
                  width: .5,
                  color: Tones.of(context).ink.withValues(alpha: .16),
                ),
              ),
      ),
      child: Row(
        spacing: 10,
        children: [
          Expanded(
            child: text(
              name,
              book ? 20 : 17,
              book: book,
              lines: 1,
              tracking: book ? -.2 : -.35,
            ),
          ),
          Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            spacing: 5,
            children: [for (final book in books) SeatedCover(book, 44)],
          ),
          ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 28),
            child: text(count, 17, color: quiet(context), align: TextAlign.end),
          ),
          WpGlyph(Icons.chevron_right, size: 16, color: quiet(context)),
        ],
      ),
    ),
    radius: 12,
    grow: false,
  );
}
