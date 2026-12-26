import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../chapter_name.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';

class TvSide extends StatelessWidget {
  const TvSide(this.session, this.book, this.r, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;

  static const edge = 96.0, words = 1210.0;
  static const _cover = Size(394, 590), _aside = .74;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Align(
      alignment: Alignment.topRight,
      child: Padding(
        padding: const EdgeInsets.only(top: 140, right: edge),
        child: ValueListenableBuilder(
          valueListenable: r.openOver.asking,
          builder: (context, asking, child) => AnimatedScale(
            scale: asking ? _aside : 1,
            alignment: Alignment.bottomRight,
            duration: motion(context, 420),
            curve: curve,
            child: AnimatedOpacity(
              opacity: asking && MediaQuery.textScalerOf(context).scale(1) > 1.1
                  ? 0
                  : 1,
              duration: motion(context, 300),
              child: child,
            ),
          ),
          child: SizedBox(
            width: _cover.width,
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.3,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  BookCover(
                    session,
                    book,
                    _cover.height,
                    lifted: true,
                    alignment: Alignment.bottomLeft,
                  ),
                  gap(36),
                  text(
                    chapterLine(words, r) ?? words.readerOpeningPages,
                    33,
                    weight: FontWeight.w600,
                    lines: 2,
                  ),
                  gap(8),
                  text(
                    book.title,
                    27,
                    color: white.withValues(alpha: .84),
                    lines: 1,
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
