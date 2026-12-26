import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'library_shelf.dart';
import 'parts.dart';
import 'seated_cover.dart';

class ShelfTiles extends StatelessWidget {
  const ShelfTiles(this.session, this.tiles, this.browse, {super.key});
  final LibrarySession session;
  final Map<String, ShelfTile> tiles;
  final ValueChanged<String> browse;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final names = {
      'reading': words.libraryFilterReading,
      'unread': words.libraryUnreadShort,
      'finished': words.libraryFilterFinished,
      'listening': words.libraryFilterListening,
      'saved': displayOf(context).abreast
          ? words.wideLibraryOnThisPhone
          : words.libraryOnThisPhone,
    };
    return TilePairs([
      for (final MapEntry(:key, :value) in names.entries)
        if (tiles[key] case final tile?)
          _Tile(session, value, tile, () => browse(key)),
    ]);
  }
}

class _Tile extends StatelessWidget {
  const _Tile(this.session, this.name, this.tile, this.open);
  final LibrarySession session;
  final String name;
  final ShelfTile tile;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(name, PhoneText.body.size, weight: FontWeight.w600, tracking: -.4),
        text(
          grouped(context, tile.count),
          PhoneText.body.size,
          color: quiet(context),
          tracking: -.3,
        ),
      ],
    );
    final pile = CoverPile(session, tile.books, 66, step: 11);
    return FrontPanel(
      '$name, ${bookCount(context, tile.count)}',
      open,
      radius: UiCorner.lifted,
      padding: const EdgeInsets.fromLTRB(15, 13, 13, 13),
      child: largeText(context)
          ? Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                Expanded(child: words),
                pile,
              ],
            )
          : SizedBox(
              height: 92,
              width: double.infinity,
              child: Stack(
                children: [
                  words,
                  PositionedDirectional(end: 0, bottom: 0, child: pile),
                ],
              ),
            ),
    );
  }
}

class SeriesPiles extends StatelessWidget {
  const SeriesPiles(
    this.session,
    this.series,
    this.open,
    this.all, {
    super.key,
  });
  final LibrarySession session;
  final List<CollectionRef> series;
  final ValueChanged<CollectionRef> open;
  final VoidCallback all;

  @override
  Widget build(BuildContext context) {
    final wide = giantText(context) ? 250.0 : 152.0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        FrontHeading(context.words.librarySeries, open: all),
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          clipBehavior: Clip.none,
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 20,
            children: [
              for (final one in series)
                Press(
                  '${one.name}, ${seriesStanding(context, one)}',
                  () => open(one),
                  SizedBox(
                    width: wide,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        CoverPile(session, one.covers, 156, step: 12),
                        gap(11),
                        WholeWords(
                          one.name,
                          PhoneText.second.size,
                          room: wide,
                          lines: giantText(context)
                              ? 3
                              : largeText(context)
                              ? 2
                              : 1,
                          tracking: -.2,
                        ),
                        text(
                          seriesStanding(context, one),
                          PhoneText.note.size,
                          color: quiet(context),
                        ),
                      ],
                    ),
                  ),
                  radius: UiCorner.small,
                ),
            ],
          ),
        ),
      ],
    );
  }
}

String seriesStanding(BuildContext context, CollectionRef one) {
  final count = one.count ?? one.covers.length;
  return one.read > 0
      ? context.words.libraryFinishedOf(one.read, count)
      : bookCount(context, count);
}

class NameRow extends StatelessWidget {
  const NameRow(
    this.session,
    this.name,
    this.count,
    this.books,
    this.open, {
    this.last = false,
    this.written = false,
    super.key,
  });
  final LibrarySession session;
  final String name;
  final int? count;
  final List<CoverRef> books;
  final VoidCallback open;
  final bool last, written;

  @override
  Widget build(BuildContext context) => Press(
    [name, if (count case final n?) bookCount(context, n)].join(', '),
    open,
    Container(
      margin: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      padding: const EdgeInsets.symmetric(vertical: 6),
      constraints: const BoxConstraints(minHeight: 62),
      decoration: BoxDecoration(
        border: last ? null : Border(bottom: hairline(context)),
      ),
      child: Row(
        spacing: 10,
        children: [
          Expanded(
            child: text(
              name,
              PhoneText.body.size,
              weight: written ? FontWeight.w600 : null,
              lines: giantText(context) ? 3 : 1,
              tracking: -.35,
            ),
          ),
          if (!largeText(context))
            Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              spacing: 5,
              children: [
                for (final book in books.take(2))
                  SeatedCover(session, book, 44, marked: false),
              ],
            ),
          if (count case final n?)
            ConstrainedBox(
              constraints: const BoxConstraints(minWidth: 28),
              child: text(
                grouped(context, n),
                PhoneText.body.size,
                color: quiet(context),
                align: TextAlign.end,
              ),
            ),
          WpGlyph(Icons.chevron_right, size: 16, color: quiet(context)),
        ],
      ),
    ),
    radius: UiCorner.cell,
    grow: false,
  );
}
