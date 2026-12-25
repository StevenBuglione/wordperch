import '../../../data/api.dart';
import '../../../data/discovery.dart';
import '../../../domain/reading_pace.dart';
import '../../book_overview.dart';
import '../../reading_spot.dart';

class ChapterPlace {
  const ChapterPlace(this.at, {this.gone});
  final int at;
  final double? gone;

  static ChapterPlace? of(Details details, ReadingSpot? spot) {
    final book = details.book, chapters = details.chapters;
    if (chapters.isEmpty || book.percent >= 100) return null;
    if (spot?.left case (:final href, :final offset)) {
      final at = chapters.indexWhere((one) => one['href'] == href);
      if (at >= 0) {
        final length = chapters[at]['length'] as int? ?? 0;
        return ChapterPlace(
          at,
          gone: length < 1 ? null : _part(offset, length),
        );
      }
    }
    if (book.percent <= 0) return null;
    final at = chapters.indexWhere((one) => one['chapter'] == book.chapter);
    return at < 0 ? null : ChapterPlace(at, gone: _gone(details, chapters[at]));
  }

  static double? _gone(Details details, Json here) {
    final left = details.book.chapterWordsLeft;
    final words = here['words'] as int? ?? 0;
    return left == null || words < 1 ? null : _part(words - left, words);
  }

  static double _part(int done, int all) => (done / all).clamp(0.0, 1.0);

  int? minutes(ReadingPace pace, Details details) =>
      pace.section(details.chapters[at], fraction: gone ?? 0);
}
