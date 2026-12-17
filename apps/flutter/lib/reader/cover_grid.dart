import '../ui/browse_layout.dart';
import 'i18n/language.dart';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'library_session.dart';
import 'shelves.dart';

double libraryInset(BuildContext context) {
  final d = displayOf(context);
  return d.couch
      ? 96
      : d.mobile
      ? 20
      : d.w >= 1100
      ? 64
      : 40;
}

class CoverGrid extends StatelessWidget {
  const CoverGrid(this.session, this.books, this.open, {super.key});
  final LibrarySession session;
  final List<CatalogBook> books;
  final BookAction open;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final spacing = d.spacing;
    final rowGap = spacing * 1.3;
    final track = d.couch ? 5.0 : 3.0;
    // Sliver constraints change at each scroll offset. Keep the delegate
    // for this build while the width is stable. A new book list, text scale
    // or display rebuild creates a fresh builder and resets both values.
    double? lastWidth;
    SliverGrid? grid;
    return SliverPadding(
      padding: EdgeInsets.symmetric(horizontal: libraryInset(context)),
      sliver: SliverLayoutBuilder(
        builder: (context, box) {
          final width = box.crossAxisExtent;
          if (width == lastWidth && grid != null) return grid!;
          lastWidth = width;
          // An embedded pane can be narrower than the display preset.
          final columns = math.min(
            d.columns,
            math.max(
              1,
              ((width + spacing) / ((d.mobile ? 82 : 116) + spacing)).floor(),
            ),
          );
          final h = (width - (columns - 1) * spacing) / columns / .68;
          return grid = SliverGrid.builder(
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
              crossAxisCount: columns,
              mainAxisSpacing: rowGap,
              crossAxisSpacing: spacing,
              mainAxisExtent: h + track + (d.couch ? 12 : 4),
            ),
            itemCount: books.length,
            itemBuilder: (context, i) => _LibraryTile(
              session,
              books[i],
              open,
              h,
              track,
              key: ValueKey(books[i].id),
            ),
          );
        },
      ),
    );
  }
}

class _LibraryTile extends StatelessWidget {
  const _LibraryTile(
    this.session,
    this.book,
    this.open,
    this.height,
    this.track, {
    super.key,
  });
  final CatalogBook book;
  final LibrarySession session;
  final BookAction open;
  final double height, track;
  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          container: true,
          child: Press(
            book.title,
            () => open(book),
            BookCover(session, book, height, lifted: true),
            radius: displayOf(context).couch ? 10 : 7,
          ),
        ),
        const Spacer(),
        if (book.percent > 0 && book.percent < 100)
          Semantics(
            container: true,
            child: LinearProgressIndicator(
              minHeight: track,
              semanticsLabel: context.words.libraryPercentRead(book.percent),
              value: book.percent / 100,
              color: Tones.of(context).ink,
              backgroundColor: Tones.of(context).control,
              borderRadius: BorderRadius.circular(5),
            ),
          ),
      ],
    );
  }
}
