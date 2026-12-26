import 'printed_chapters.dart';

typedef SpanPart = ({int section, int first, int count, int size});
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
      return ChapterSpan([_part(section, 0, length)]);
    }
    final PrintedChapter(:from, :to) = chapter;
    final last = to.offset > 0 ? to.section : to.section - 1;
    SpanPart part(int i) {
      final start = i == from.section ? from : (section: i, offset: 0);
      final size = there(
        printed.between(
          start,
          i == to.section ? to : (section: i + 1, offset: 0),
        ),
      );
      if (i != section) {
        final first = there(printed.between((section: i, offset: 0), start));
        return (section: i, first: first, count: size, size: size);
      }
      return _part(
        i,
        i == from.section ? here(from.offset) : 0,
        i == to.section ? here(to.offset) : length,
        from.section == last ? null : size,
      );
    }

    return ChapterSpan([for (var i = from.section; i <= last; i++) part(i)]);
  }

  static SpanPart _part(int section, int first, int end, [int? size]) {
    final count = end > first ? end - first : 0;
    return (section: section, first: first, count: count, size: size ?? count);
  }

  final List<SpanPart> parts;

  int get total => parts.fold(0, (sum, part) => sum + part.size);

  int done(int section, int unit) {
    var sum = 0;
    for (final part in parts) {
      if (part.section == section) {
        final gone = (unit - part.first).clamp(0, part.count);
        return sum + _scaled(gone, part.count, part.size);
      }
      sum += part.size;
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
      if (left < part.size) {
        final unit = part.first + _scaled(left, part.size, part.count);
        return (section: part.section, unit: unit);
      }
      left -= part.size;
    }
    final end = parts.last;
    return (section: end.section, unit: end.first + end.count);
  }

  static int _scaled(int amount, int whole, int other) =>
      whole == other || whole == 0 ? amount : (amount * other / whole).round();
}
