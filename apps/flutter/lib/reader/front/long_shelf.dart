import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/filing.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../cover_press.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'parts.dart';
import 'reading_length.dart';
import 'seated_cover.dart';

enum ShelfOrder { title, unread, short }

class LongShelf extends StatefulWidget {
  const LongShelf(
    this.session,
    this.title,
    this.books,
    this.open, {
    this.wide = false,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final List<CatalogBook> books;
  final BookAction open;
  final bool wide;

  @override
  State<LongShelf> createState() => _LongShelfState();
}

class _LongShelfState extends State<LongShelf> {
  static const _sorted = 12;
  ShelfOrder order = ShelfOrder.title;

  int _length(CatalogBook book) => readingMinutes(context, book) ?? 0;

  List<CatalogBook> _arranged() {
    int byTitle(CatalogBook a, CatalogBook b) =>
        filedTitle(a.title).compareTo(filedTitle(b.title));
    int done(CatalogBook book) => book.status == 'finished' ? 1 : 0;
    return [...widget.books]..sort(
      (a, b) => switch (order) {
        ShelfOrder.title => byTitle(a, b),
        ShelfOrder.unread => switch (done(a).compareTo(done(b))) {
          0 => byTitle(a, b),
          final way => way,
        },
        ShelfOrder.short => _length(a).compareTo(_length(b)),
      },
    );
  }

  Widget? _sorts() {
    final words = context.words;
    if (widget.books.length <= _sorted) return null;
    final ways = {
      ShelfOrder.title: words.librarySortTitle,
      if (widget.books.any((b) => b.status == 'finished'))
        ShelfOrder.unread: words.libraryUnreadFirst,
      if (widget.books.every((b) => _length(b) > 0))
        ShelfOrder.short: words.libraryShortestFirst,
    };
    if (ways.length < 2) return null;
    return GlassMenuButton<ShelfOrder>(
      label: words.librarySortBy(ways[order]),
      choose: (next) => setState(() => order = next),
      items: [
        for (final MapEntry(:key, :value) in ways.entries)
          GlassMenuItem(key, value, null, checked: key == order),
      ],
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 3,
          children: [
            text(ways[order]!, PhoneText.second.size, color: quiet(context)),
            WpGlyph(Icons.expand_more, size: 17, color: quiet(context)),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final sorts = _sorts();
    final heading = FrontHeading(widget.title);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (sorts == null)
          heading
        else if (giantText(context)) ...[
          heading,
          Padding(
            padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 10),
            child: sorts,
          ),
        ] else
          Row(
            children: [
              Expanded(child: heading),
              Padding(
                padding: const EdgeInsetsDirectional.only(
                  end: UiEdge.page,
                  bottom: 14,
                ),
                child: sorts,
              ),
            ],
          ),
        TitledGrid(widget.session, _arranged(), widget.open, wide: widget.wide),
      ],
    );
  }
}

class TitledGrid extends StatelessWidget {
  const TitledGrid(
    this.session,
    this.books,
    this.open, {
    this.wide = false,
    super.key,
  });
  final LibrarySession session;
  final List<CatalogBook> books;
  final BookAction open;
  final bool wide;

  @override
  Widget build(BuildContext context) => giantText(context)
      ? Column(
          children: [
            for (final (i, book) in books.indexed)
              GiantBook(
                session,
                book,
                open,
                last: i == books.length - 1,
                key: ValueKey(book.id),
              ),
          ],
        )
      : Padding(
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          child: LayoutBuilder(builder: _grid),
        );

  Widget _grid(BuildContext context, BoxConstraints box) {
    final roomy = box.maxWidth >= 560;
    final least = largeText(context) ? 220.0 : 150.0;
    final across = roomy
        ? ((box.maxWidth + 18) / (least + 18)).floor().clamp(2, 8)
        : largeText(context) || wide
        ? 2
        : 3;
    final cell = (box.maxWidth - 18 * (across - 1)) / across;
    return SizedBox(
      width: double.infinity,
      child: Wrap(
        spacing: 18,
        runSpacing: 24,
        children: [
          for (final book in books)
            SizedBox(
              key: ValueKey(book.id),
              width: cell,
              child: _cell(context, book, cell),
            ),
        ],
      ),
    );
  }

  Widget _cell(BuildContext context, CatalogBook book, double cell) {
    final note = placeStanding(context, book);
    return CoverPress(
      session,
      book,
      [book.title, ?note].join(', '),
      () => open(book),
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: cell,
            height: cell * 1.5,
            child: Align(
              alignment: AlignmentDirectional.bottomStart,
              child: linkedCover(
                context,
                book.id,
                SeatedCover(
                  session,
                  CoverRef.of(book),
                  cell * 1.5,
                  widest: cell,
                ),
              ),
            ),
          ),
          gap(9),
          WholeWords(
            book.title,
            PhoneText.second.size,
            room: cell,
            lines: 3,
            tracking: -.2,
          ),
          if (note != null) ...[
            gap(2),
            text(note, PhoneText.note.size, color: quiet(context)),
          ],
        ],
      ),
      radius: UiCorner.small,
    );
  }
}

class GiantBook extends StatelessWidget {
  const GiantBook(
    this.session,
    this.book,
    this.open, {
    this.last = false,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final bool last;

  @override
  Widget build(BuildContext context) {
    final note = placeStanding(context, book);
    return CoverPress(
      session,
      book,
      [book.title, ?note].join(', '),
      () => open(book),
      Container(
        margin: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        padding: const EdgeInsets.symmetric(vertical: 14),
        decoration: BoxDecoration(
          border: last ? null : Border(bottom: hairline(context)),
        ),
        child: Row(
          spacing: 14,
          children: [
            linkedCover(
              context,
              book.id,
              SeatedCover(session, CoverRef.of(book), 96, widest: 64),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  WholeWords(
                    book.title,
                    PhoneText.second.size,
                    room: pageRoom(context, 78),
                    tracking: -.2,
                  ),
                  if (note != null)
                    text(note, PhoneText.note.size, color: quiet(context)),
                ],
              ),
            ),
          ],
        ),
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}
