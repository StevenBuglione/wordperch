import '../../../data/api.dart';
import '../../../data/discovery.dart';
import '../../../domain/printed_chapters.dart';
import '../../../domain/reading_pace.dart';
import '../../reading_spot.dart';

class ChapterPlace {
  const ChapterPlace(this.at, {this.gone});
  final int at;
  final double? gone;

  static ChapterPlace? of(Details details, ReadingSpot? spot) {
    final book = details.book, chapters = details.chapters;
    if (chapters.isEmpty || book.percent >= 100) return null;
    if (details.printed case final printed?) {
      return _printed(details, printed, spot);
    }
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

  static ChapterPlace? _printed(
    Details details,
    PrintedChapters printed,
    ReadingSpot? spot,
  ) {
    if (spot?.left case (:final href, :final offset)) {
      final chapter = printed.holding(href, offset);
      final at = chapter == null ? -1 : printed.all.indexOf(chapter);
      if (at >= 0) {
        final here = (section: printed.fileOf(href), offset: offset);
        return ChapterPlace(at, gone: printed.shareRead(chapter!, here));
      }
    }
    final at = details.current;
    return at < 0 ? null : ChapterPlace(at, gone: details.currentShare);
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
