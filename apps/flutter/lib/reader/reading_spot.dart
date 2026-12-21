import '../data/catalog.dart';
import '../data/reading_settings.dart';
import 'reading_session.dart';

class ReadingSpot {
  const ReadingSpot(
    this.book,
    this.way,
    this.chapter,
    this.percent, {
    this.wpm,
  });
  final CatalogBook book;
  final ReadingWay way;
  final int? chapter, wpm;
  final int percent;

  factory ReadingSpot.saved(CatalogBook book, ReadingSession r) {
    final fraction = r.bookFraction;
    return ReadingSpot(
      book,
      r.focus
          ? ReadingWay.focus
          : r.listening
          ? ReadingWay.listen
          : ReadingWay.page,
      r.section + 1,
      fraction == null ? book.percent : (fraction * 100).floor(),
      wpm: r.focus ? r.wpm : null,
    );
  }
}
