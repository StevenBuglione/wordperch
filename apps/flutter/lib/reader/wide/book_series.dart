import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../cover_press.dart';
import '../front/parts.dart';
import '../front/reading_length.dart';
import '../front/seated_cover.dart';
import '../library_session.dart';
import '../shelves.dart';

class BookSeries extends StatelessWidget {
  const BookSeries(
    this.session,
    this.title,
    this.books,
    this.open, {
    required this.here,
    this.all,
    super.key,
  });
  factory BookSeries.of(BookShelf shelf, CatalogBook known) => BookSeries(
    shelf.session,
    shelf.row.title,
    shelf.row.books,
    shelf.open,
    here: known,
    all: shelf.seeAll,
  );
  final LibrarySession session;
  final String title;
  final List<CatalogBook> books;
  final BookAction open;
  final CatalogBook here;
  final VoidCallback? all;

  static const most = 7;

  Iterable<(int, CatalogBook)> get _near {
    final at = math.max(0, books.indexWhere((book) => book.id == here.id));
    final from = math.max(0, math.min(at - 2, books.length - most));
    return books.indexed.skip(from).take(most);
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      FrontHeading(title, open: all),
      for (final (i, book) in _near)
        _Volume(
          session,
          book,
          book.volumeNumber ?? '${i + 1}',
          standing: placeStanding(context, book.id == here.id ? here : book),
          here: book.id == here.id,
          open: open,
        ),
    ],
  );
}

class _Volume extends StatelessWidget {
  const _Volume(
    this.session,
    this.book,
    this.number, {
    required this.standing,
    required this.here,
    required this.open,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String number;
  final String? standing;
  final bool here;
  final BookAction open;

  static const _inset = 10.0;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final standing = this.standing;
    final line = DecoratedBox(
      decoration: BoxDecoration(
        color: here ? tone.ink.withValues(alpha: .09) : null,
        borderRadius: BorderRadius.circular(UiCorner.cell),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: _inset, vertical: 8),
        child: Row(
          spacing: 12,
          children: [
            ConstrainedBox(
              constraints: const BoxConstraints(minWidth: 18),
              child: text(
                number,
                PhoneText.body.size,
                color: here ? tone.ink : tone.coverCaption,
                weight: FontWeight.w600,
              ),
            ),
            SizedBox(
              width: 38,
              height: 56,
              child: Center(
                child: SeatedCover(session, CoverRef.of(book), 56, widest: 38),
              ),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 1,
                children: [
                  text(
                    book.title,
                    PhoneText.body.size,
                    weight: here ? FontWeight.w600 : null,
                    tracking: -.35,
                    height: 1.2,
                    lines: 2,
                  ),
                  if (standing != null)
                    text(
                      standing,
                      PhoneText.second.size,
                      color: tone.coverCaption,
                      tracking: -.2,
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page - _inset),
      child: here
          ? Semantics(selected: true, child: line)
          : CoverPress(
              session,
              book,
              [number, book.title, ?standing].join(', '),
              () => open(book),
              line,
              radius: UiCorner.cell,
              grow: false,
            ),
    );
  }
}
