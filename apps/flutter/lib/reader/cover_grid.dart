import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/browse_layout.dart';
import '../ui/cover_lift.dart';
import '../ui/cut_at_word.dart';
import '../ui/ground.dart';
import 'artwork.dart';
import 'collection_chrome.dart';
import 'components.dart';
import 'cover_press.dart';
import 'cover_stage.dart';
import 'front/parts.dart' show readingGold;
import 'front/reading_length.dart';
import 'library_session.dart';
import 'settings/heading.dart';
import 'shelves.dart';
import 'wide/column.dart';
import 'wide/library.dart';

double libraryInset(BuildContext context) {
  final d = displayOf(context);
  return d.discoveryEdge;
}

class LibraryGround extends StatelessWidget {
  const LibraryGround(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => displayOf(context).mobile
      ? ToneGround(
          Tones.of(context).navigationCanvas,
          child: Material(type: MaterialType.transparency, child: child),
        )
      : child;
}

Future<void> showBookGrid(BuildContext context, String title, CoverGrid grid) =>
    showPage<void>(
      context,
      CollectionDock.browse(
        context,
        Subpage.flowing(
          title,
          (context) => LibraryGround(
            CustomScrollView(
              slivers: [
                const SliverToBoxAdapter(child: HeadingRoom()),
                const SliverToBoxAdapter(child: SizedBox(height: 12)),
                grid,
                const SliverToBoxAdapter(child: CollectionClearance()),
              ],
            ),
          ),
        ),
      ),
      allowSnapshotting: false,
    );

class CoverGrid extends StatelessWidget {
  const CoverGrid(
    this.session,
    this.books,
    this.open, {
    this.framed = false,
    super.key,
  });
  final LibrarySession session;
  final List<CatalogBook> books;
  final BookAction open;
  final bool framed;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final spacing = d.spacing;
    final rowGap = d.wide && !d.couch ? 27.0 : spacing * 1.3;
    final track = d.couch ? 5.0 : 3.0;
    final label = MediaQuery.textScalerOf(context).scale(
      d.couch
          ? 23
          : d.panelLayout
          ? 17
          : 15,
    );
    double? lastWidth;
    SliverGrid? grid;
    return SliverPadding(
      padding: EdgeInsets.symmetric(
        horizontal: framed && d.roomy
            ? WideColumn.side(context)
            : libraryInset(context),
      ),
      sliver: SliverLayoutBuilder(
        builder: (context, box) {
          final width = box.crossAxisExtent;
          if (width == lastWidth && grid != null) return grid!;
          lastWidth = width;
          final columns = d.roomy
              ? WideLibrary.across(context, width)
              : math.min(
                  d.columns,
                  math.max(
                    1,
                    ((width + spacing) / ((d.mobile ? 82 : 116) + spacing))
                        .floor(),
                  ),
                );
          final h = (width - (columns - 1) * spacing) / columns / .68;
          return grid = SliverGrid.builder(
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
              crossAxisCount: columns,
              mainAxisSpacing: rowGap,
              crossAxisSpacing: spacing,
              mainAxisExtent: h + track + label * 4.2 + 12,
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
          child: CoverPress(
            session,
            book,
            book.title,
            () => open(book),
            CoverLift(
              displayOf(context).mobile
                  ? linkedJacket(
                      context,
                      BookCover(
                        session,
                        book,
                        height,
                        lifted: true,
                        alignment: Alignment.bottomCenter,
                      ),
                    )
                  : BookCover(session, book, height, lifted: true),
            ),
            radius: displayOf(context).couch ? 10 : 7,
          ),
        ),
        gap(3),
        if (book.share case final share? when share < 100)
          Semantics(
            container: true,
            child: LinearProgressIndicator(
              minHeight: track,
              semanticsLabel: soFar(context, book),
              value: share / 100,
              color: readingGold(context),
              backgroundColor: Tones.of(context).control,
              borderRadius: BorderRadius.circular(5),
            ),
          )
        else
          gap(track),
        gap(6),
        CutAtWord(
          book.title,
          type(
            displayOf(context).couch
                ? 23
                : displayOf(context).panelLayout
                ? 17
                : 15,
            bold:
                !displayOf(context).panelLayout ||
                MediaQuery.boldTextOf(context),
            optical:
                displayOf(context).mobile ||
                Tones.of(context) == Tones.phoneDark,
            tracking: -.3,
            color: Tones.of(context).ink,
          ),
          lines: 2,
        ),
        if (book.author != null)
          text(
            book.author!,
            displayOf(context).couch
                ? 21
                : displayOf(context).panelLayout
                ? 16
                : onPhone(context, 13, 14),
            lines: 1,
            color: muted,
          ),
      ],
    );
  }
}
