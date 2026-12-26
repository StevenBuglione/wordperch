import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../domain/book_outline.dart';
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
    this.left,
    this.here = false,
    this.chapterTitle,
  });
  final CatalogBook book;
  final ReadingWay way;
  final int? chapter, wpm;
  final int percent;
  final ReadyChapter? ready;
  final ({String href, int offset})? left;
  final bool here;
  final String? chapterTitle;
  int? get chapterSaid => saidNumber(chapter, chapterTitle);
  int? get share => here ? percent : book.share;

  factory ReadingSpot.saved(CatalogBook book, ReadingSession r) {
    final fraction = r.stopped.fraction, place = r.stopped.place;
    final at = (place.chapter, place.offset);
    return ReadingSpot(
      book,
      r.focus
          ? ReadingWay.focus
          : r.listening
          ? ReadingWay.listen
          : ReadingWay.page,
      chapterNumber(r, at),
      fraction == null ? book.percent : readPercent(fraction),
      wpm: r.focus ? r.wpm : null,
      left: (href: r.edition.chapters[place.chapter], offset: place.offset),
      here: fraction != null,
      chapterTitle: chapterTitleOf(r, at),
      ready:
          r.playback.mobilePace &&
              book.loan == null &&
              !r.original &&
              !r.listening &&
              place.chapter == r.section &&
              r.text.isNotEmpty
          ? ReadyChapter(
              bookId: book.id,
              edition: r.edition,
              href: r.href,
              offset: place.offset,
              source: r.text,
              look: r.look,
              sections: r.sections,
              printed: r.printed,
              markup: r.markup,
              family: r.pageFamily,
              pages: PageLayoutCache(r.pages.current),
            )
          : null,
    );
  }
}
