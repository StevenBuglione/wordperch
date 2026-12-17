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
    final caption =
        MediaQuery.textScalerOf(context).scale(
              d.couch
                  ? 26
                  : d.mobile
                  ? 14
                  : 15,
            ) *
            (d.couch ? 2.7 : 3.9) +
        2;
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
              mainAxisExtent: h + track + (d.couch ? 32 : 16) + caption,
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

class _LibraryTile extends StatefulWidget {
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
  State<_LibraryTile> createState() => _LibraryTileState();
}

class _LibraryTileState extends State<_LibraryTile> {
  bool focused = false;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final b = widget.book;
    final tv = d.couch;
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      includeSemantics: false,
      onFocusChange: (v) {
        if (tv && mounted) setState(() => focused = v);
      },
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: tv ? 16 : 8,
        children: [
          Semantics(
            container: true,
            child: Press(
              b.title,
              () => widget.open(b),
              BookCover(widget.session, b, widget.height, lifted: true),
              radius: tv
                  ? 10
                  : d.mobile
                  ? 6
                  : 7,
            ),
          ),
          SizedBox(
            height: widget.track,
            child: b.percent <= 0
                ? null
                : Semantics(
                    container: true,
                    child: LinearProgressIndicator(
                      semanticsLabel: context.words.libraryPercentRead(
                        b.percent,
                      ),
                      value: b.percent.clamp(0, 100) / 100,
                      color: Tones.of(context).ink,
                      backgroundColor: Tones.of(context).control,
                      borderRadius: BorderRadius.circular(5),
                    ),
                  ),
          ),
          Expanded(
            child: ExcludeSemantics(
              child: AnimatedSlide(
                duration: motion(context, 160),
                curve: curve,
                offset: tv && !focused ? const Offset(0, .08) : Offset.zero,
                child: AnimatedOpacity(
                  duration: motion(context, 160),
                  opacity: !tv || focused ? 1 : 0,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 2,
                    children: [
                      text(
                        b.title,
                        tv
                            ? 26
                            : d.mobile
                            ? 14
                            : 15,
                        bold: true,
                        lines: tv ? 1 : 2,
                      ),
                      if (b.author case final writer?)
                        text(writer, tv ? 24 : 13, color: muted, lines: 1),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
