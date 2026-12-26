import 'printed_chapters.dart';

typedef SpanPart = ({int section, int first, int count});
typedef SpanPlace = ({int section, int unit});

class ChapterSpan {
  const ChapterSpan(this.parts);

  factory ChapterSpan.letters(
    PrintedChapters? printed,
    PrintedChapter? chapter,
    int section,
    int length,
  ) => ChapterSpan._around(
    printed,
    chapter,
    section,
    length,
    here: (offset) => offset,
    there: (amount) => amount.letters,
  );

  factory ChapterSpan.words(
    PrintedChapters? printed,
    PrintedChapter? chapter,
    int section,
    int length, {
    required int Function(int offset) word,
  }) => ChapterSpan._around(
    printed,
    chapter,
    section,
    length,
    here: word,
    there: (amount) => amount.words,
  );

  factory ChapterSpan._around(
    PrintedChapters? printed,
    PrintedChapter? chapter,
    int section,
    int length, {
    required int Function(int offset) here,
    required int Function(ReadingAmount amount) there,
  }) {
    if (printed == null || chapter == null) {
      return ChapterSpan([(section: section, first: 0, count: length)]);
    }
    final PrintedChapter(:from, :to) = chapter;
    final last = to.offset > 0 ? to.section : to.section - 1;
    return ChapterSpan([
      for (var i = from.section; i <= last; i++)
        if (i == section)
          _part(
            i,
            i == from.section ? here(from.offset) : 0,
            i == to.section ? here(to.offset) : length,
          )
        else
          (
            section: i,
            first: i == from.section
                ? there(printed.between((section: i, offset: 0), from))
                : 0,
            count: there(
              printed.between(
                i == from.section ? from : (section: i, offset: 0),
                i == to.section ? to : (section: i + 1, offset: 0),
              ),
            ),
          ),
    ]);
  }

  static SpanPart _part(int section, int first, int end) =>
      (section: section, first: first, count: end > first ? end - first : 0);

  final List<SpanPart> parts;

  int get total => parts.fold(0, (sum, part) => sum + part.count);

  int done(int section, int unit) {
    var sum = 0;
    for (final part in parts) {
      if (part.section == section) {
        return sum + (unit - part.first).clamp(0, part.count);
      }
      sum += part.count;
    }
    return sum;
  }

  double share(int section, int unit) {
    final whole = total;
    return whole == 0 ? 0 : done(section, unit) / whole;
  }

  SpanPlace place(int done) {
    var left = done < 0 ? 0 : done;
    for (final part in parts) {
      if (left < part.count) {
        return (section: part.section, unit: part.first + left);
      }
      left -= part.count;
    }
    final end = parts.last;
    return (section: end.section, unit: end.first + end.count);
  }
}
