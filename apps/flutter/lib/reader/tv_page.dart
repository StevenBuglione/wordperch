import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'chapter_name.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'page_room.dart';
import 'reading_session.dart';
import 'tv/pages.dart';

class TvPage extends StatelessWidget {
  const TvPage(
    this.book,
    this.r, {
    required this.covered,
    required this.child,
    super.key,
  });
  final CatalogBook book;
  final ReadingSession r;
  final bool covered;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final palette = PageTone.of(context, r).palette(context);
    final quiet = TvPages.quiet(palette.ink);
    final beside = TvPages.beside(context, r);
    final width = TvPages.width(r.look, beside);
    final chapter = chapterLine(context.words, r);
    Widget name(String value) => text(
      value,
      26,
      color: quiet,
      align: TextAlign.center,
      lines: 1,
      tracking: -.1,
    );
    return ColoredBox(
      color: palette.background,
      child: Stack(
        fit: StackFit.expand,
        children: [
          PageRoom(
            top: TvPages.top,
            foot: TvPages.foot,
            clear: TvPages.foot,
            child: child,
          ),
          Positioned(
            top: TvPages.head,
            left: 0,
            right: 0,
            child: Center(
              child: SizedBox(
                width: width,
                child: MediaQuery.withClampedTextScaling(
                  maxScaleFactor: 1.4,
                  child: beside == 2
                      ? Row(
                          children: [
                            Expanded(child: name(book.title)),
                            const SizedBox(width: TvPages.gutter),
                            Expanded(child: name(chapter ?? '')),
                          ],
                        )
                      : name([book.title, ?chapter].join('  ·  ')),
                ),
              ),
            ),
          ),
          Positioned(
            left: 96,
            right: 96,
            bottom: TvPages.rowBottom + 16,
            child: AnimatedOpacity(
              opacity: covered || ModalRoute.isCurrentOf(context) == false
                  ? 0
                  : 1,
              duration: motion(context, 140),
              child: ListenableBuilder(
                listenable: r.numbered,
                builder: (context, _) =>
                    name(_left(context.words, beside) ?? ''),
              ),
            ),
          ),
        ],
      ),
    );
  }

  String? _left(ReaderStrings words, int beside) {
    final pages = r.numbered, after = pages.leftInChapter;
    if (after == null || r.offset >= r.text.length || !countsDown(r)) {
      return null;
    }
    final index = pages.place?.index ?? 0;
    final last = index - index % beside + beside - 1;
    final left = math.max(0, after + index - last);
    return !pages.chapterCounted
        ? words.readerPillPagesAbout(math.max(2, left))
        : switch (left) {
            0 => words.readerPillLastPage,
            1 => words.readerPillOnePage,
            _ => words.readerPillPages(left),
          };
  }
}
