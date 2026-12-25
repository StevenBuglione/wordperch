import 'book_outline.dart';

typedef BookPart = ({String title, int first, int last});

List<BookPart> bookParts(List<OutlineEntry> outline, List<int> chapters) {
  if (outline.isEmpty || chapters.isEmpty) return const [];
  final top = outline
      .map((entry) => entry.depth)
      .reduce((a, b) => a < b ? a : b);
  final heads = [
    for (final (i, entry) in outline.indexed)
      if (entry.depth == top) i,
  ];
  final parts = <BookPart>[];
  for (final (i, head) in heads.indexed) {
    final from = outline[head].section;
    final end = i + 1 < heads.length ? heads[i + 1] : outline.length;
    final until = end < outline.length ? outline[end].section : null;
    final inside = [
      for (final (at, section) in chapters.indexed)
        if (section >= from && (until == null || section < until)) at,
    ];
    if (end - head < 2 || inside.length < 2) continue;
    parts.add((
      title: outline[head].title,
      first: inside.first,
      last: inside.last,
    ));
  }
  if (parts.length < 2) return const [];
  return [
    for (final (i, part) in parts.indexed)
      (
        title: part.title,
        first: i == 0 ? 0 : part.first,
        last: i + 1 < parts.length
            ? parts[i + 1].first - 1
            : chapters.length - 1,
      ),
  ];
}
