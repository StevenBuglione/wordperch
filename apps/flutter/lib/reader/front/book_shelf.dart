import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/whole_label.dart';
import '../artwork.dart';
import '../cover_press.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'parts.dart';
import 'reading_length.dart';
import 'seated_cover.dart';

class ShelfGrid extends StatelessWidget {
  const ShelfGrid(
    this.session,
    this.books,
    this.open, {
    this.across = 3,
    this.named = false,
    super.key,
  });
  final LibrarySession session;
  final List<CatalogBook> books;
  final BookAction open;
  final int across;
  final bool named;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    child: LayoutBuilder(
      builder: (context, box) {
        final fewer =
            giantText(context) || coversShown(context) != CoversShown.grid;
        final columns = fewer ? 2 : across;
        final cell = (box.maxWidth - 18 * (columns - 1)) / columns;
        return Column(
          spacing: named ? 28 : 22,
          children: [
            for (var row = 0; row < books.length; row += columns)
              Row(
                crossAxisAlignment: named
                    ? CrossAxisAlignment.start
                    : CrossAxisAlignment.end,
                spacing: 18,
                children: [
                  for (final book in books.skip(row).take(columns))
                    SizedBox(
                      width: cell,
                      child: _GridBook(session, book, open, cell, named: named),
                    ),
                ],
              ),
          ],
        );
      },
    ),
  );
}

class _GridBook extends StatelessWidget {
  const _GridBook(
    this.session,
    this.book,
    this.open,
    this.cell, {
    required this.named,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final double cell;
  final bool named;

  Widget _standing(BuildContext context) {
    final byline = named && book.startedIn == null;
    final said = text(
      (byline ? book.author : bookStanding(context, book)) ?? '',
      PhoneText.note.size,
      lines: 1,
      color: quiet(context),
    );
    return byline ? said : FitLine(said);
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      CoverPress(
        session,
        book,
        [book.title, ?book.author, ?bookStanding(context, book)].join(', '),
        () => open(book),
        linkedCover(
          context,
          book.id,
          SeatedCover(session, CoverRef.of(book), cell * 1.5, widest: cell),
        ),
        radius: UiCorner.small,
      ),
      gap(8),
      ExcludeSemantics(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (named) ...[
              text(
                book.title,
                PhoneText.second.size,
                lines: 2,
                tracking: -.2,
                height: 1.2,
              ),
              gap(1),
            ],
            SizedBox(
              height: MediaQuery.textScalerOf(context).scale(13) * 1.3,
              child: book.status == 'reading' && book.share != null
                  ? Center(child: PlaceLine(book.percent))
                  : _standing(context),
            ),
          ],
        ),
      ),
    ],
  );
}

String? bookStanding(BuildContext context, CatalogBook book) =>
    switch (book.status) {
      'finished' => context.words.libraryStatusFinished,
      'reading' => soFar(context, book),
      _ => readingLength(context, book),
    };

class ShelfRow extends StatelessWidget {
  const ShelfRow(
    this.session,
    this.book,
    this.open, {
    this.last = false,
    this.under = false,
    this.linked = false,
    this.standing,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final bool last, under, linked;
  final String? standing;

  @override
  Widget build(BuildContext context) {
    final standing =
        this.standing ??
        (book.status == 'reading'
            ? soFar(context, book, short: true)
            : bookStanding(context, book));
    return CoverPress(
      session,
      book,
      [
        book.title,
        ?book.author,
        ?this.standing ?? bookStanding(context, book),
      ].join(', '),
      () => open(book),
      ShelfLine(
        session,
        book,
        standing: standing,
        last: last,
        under: under,
        linked: linked,
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}

class ShelfLine extends StatelessWidget {
  const ShelfLine(
    this.session,
    this.book, {
    required this.standing,
    required this.last,
    this.under = false,
    this.linked = false,
    this.edge = UiEdge.page,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String? standing;
  final bool last, under, linked;
  final double edge;

  @override
  Widget build(BuildContext context) {
    final large = largeText(context);
    final stacked = large || under;
    final cover = SeatedCover(session, CoverRef.of(book), 66, widest: 48);
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: edge),
      child: Row(
        spacing: 12,
        children: [
          SizedBox(
            width: 50,
            height: 86,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: linked ? linkedCover(context, book.id, cover) : cover,
            ),
          ),
          Expanded(
            child: Container(
              constraints: const BoxConstraints(minHeight: 86),
              padding: const EdgeInsets.symmetric(vertical: 8),
              decoration: BoxDecoration(
                border: last ? null : Border(bottom: hairline(context)),
              ),
              child: Row(
                spacing: 10,
                children: [
                  Expanded(
                    child: Column(
                      mainAxisAlignment: MainAxisAlignment.center,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(
                          book.title,
                          PhoneText.body.size,
                          lines: large ? 4 : 2,
                          tracking: -.35,
                          height: 1.2,
                        ),
                        for (final line in [
                          ?book.author,
                          if (stacked) ?standing,
                        ]) ...[
                          gap(2),
                          text(
                            line,
                            PhoneText.second.size,
                            lines: large ? 3 : 1,
                            color: quiet(context),
                            tracking: -.2,
                          ),
                        ],
                      ],
                    ),
                  ),
                  if (standing case final note? when !stacked)
                    text(
                      note,
                      PhoneText.second.size,
                      color: quiet(context),
                      tracking: -.2,
                    ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
