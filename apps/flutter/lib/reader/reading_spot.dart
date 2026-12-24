import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../domain/read_share.dart';
import 'chapter_name.dart';
import 'page_layout.dart';
import 'reading_session.dart';
import 'ready_chapter.dart';

class ReadingSpot {
  const ReadingSpot(
    this.book,
    this.way,
    this.chapter,
    this.percent, {
    this.wpm,
    this.ready,
    this.here = false,
    this.chapterTitle,
  });
  final CatalogBook book;
  final ReadingWay way;
  final int? chapter, wpm;
  final int percent;
  final ReadyChapter? ready;
  final bool here;
  final String? chapterTitle;
  int? get share => here ? percent : book.share;

  factory ReadingSpot.saved(CatalogBook book, ReadingSession r) {
    final fraction = r.bookFraction;
    return ReadingSpot(
      book,
      r.focus
          ? ReadingWay.focus
          : r.listening
          ? ReadingWay.listen
          : ReadingWay.page,
      chapterNumber(r),
      fraction == null ? book.percent : readPercent(fraction),
      wpm: r.focus ? r.wpm : null,
      here: fraction != null,
      chapterTitle: chapterTitleOf(r),
      ready:
          r.playback.mobilePace &&
              book.loan == null &&
              !r.original &&
              !r.listening &&
              r.text.isNotEmpty
          ? ReadyChapter(
              bookId: book.id,
              edition: r.edition,
              href: r.href,
              offset: r.offset,
              source: r.text,
              look: r.look,
              sections: r.sections,
              markup: r.markup,
              family: r.pageFamily,
              pages: PageLayoutCache(r.pages.current),
            )
          : null,
    );
  }
}
