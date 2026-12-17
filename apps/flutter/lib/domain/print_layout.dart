import 'dart:math' as math;
import 'text_anchor.dart';

/// From the Kotlin Original, Comic and PageMarks readers. Pages are indexed
/// from zero here. Only the HTTP boundary uses one-based page numbers.
class PrintedPage {
  const PrintedPage(this.href, this.offset, this.width, this.height);
  final String href;
  final int offset;
  final double width, height;
  double get ratio => width / height;
  bool get spread => width > 1.1 * height;
}

class PrintLayout {
  PrintLayout({
    required this.pages,
    required List<int> widths,
    required this.hasText,
    this.comic = false,
    this.rtl = false,
    this.series,
  }) : widths = [...widths]..sort() {
    if (pages.isEmpty ||
        widths.isEmpty ||
        widths.any((v) => v <= 0) ||
        pages.any(
          (p) =>
              p.href.isEmpty ||
              p.offset < 0 ||
              !p.ratio.isFinite ||
              p.width <= 0 ||
              p.height <= 0,
        )) {
      throw const FormatException('Invalid page layout');
    }
  }
  final List<PrintedPage> pages;
  final List<int> widths;
  final bool hasText, comic, rtl;
  final String? series;
  String comicKey(String id) {
    final name = series?.trim().toLowerCase() ?? '';
    return name.isEmpty ? 'book:$id' : 'series:$name';
  }

  int widthFor(double pixels) =>
      widths.where((v) => v >= pixels).firstOrNull ?? widths.last;

  int pageOf(String href, int offset) {
    final index = pages.lastIndexWhere(
      (p) => p.href == href && p.offset <= offset,
    );
    if (index >= 0) return index;
    return pages.indexWhere((p) => p.href == href);
  }

  List<List<int>> views(bool two) {
    final result = <List<int>>[];
    for (int i = 0; i < pages.length;) {
      final pair =
          two &&
          i > 0 &&
          !pages[i].spread &&
          i + 1 < pages.length &&
          !pages[i + 1].spread;
      result.add(pair ? [i, i + 1] : [i]);
      i += pair ? 2 : 1;
    }
    return result;
  }
}

class PrintedWord {
  const PrintedWord(
    this.start,
    this.end,
    this.x,
    this.y,
    this.width,
    this.height,
    this.text,
  );
  final int start, end;
  final double x, y, width, height;
  final String text;

  static int? closest(List<PrintedWord> words, double x, double y) {
    double best = double.infinity;
    int? chosen;
    for (var i = 0; i < words.length; i++) {
      final w = words[i];
      final dx = math.max(math.max(w.x - x, x - w.x - w.width), 0.0);
      final dy = math.max(math.max(w.y - y, y - w.y - w.height), 0.0);
      final distance = dx * dx + 16 * dy * dy;
      if (distance == 0) return i;
      if (distance < best) {
        best = distance;
        chosen = i;
      }
    }
    return chosen;
  }

  static ReadRange passage(List<PrintedWord> words, int a, int b) =>
      (start: words[math.min(a, b)].start, end: words[math.max(a, b)].end);
  static String excerpt(List<PrintedWord> words, int a, int b) {
    final out = StringBuffer();
    for (int i = math.min(a, b); i <= math.max(a, b); i++) {
      if (i > math.min(a, b) && words[i].start > words[i - 1].end) {
        out.write(' ');
      }
      out.write(words[i].text);
    }
    return out.toString();
  }
}

double? markDepth(
  PrintLayout layout,
  int index,
  List<PrintedWord> words,
  String href,
  int offset,
) {
  if (layout.pageOf(href, offset) != index) return null;
  if (!layout.hasText) return (offset / scanDepth).clamp(0, 1);
  return words.where((w) => w.end > offset).firstOrNull?.y ?? 0;
}

typedef PageMark = ({String href, int offset, String excerpt});
const scanDepth = 10000;
PageMark markOn(
  PrintLayout layout,
  int index,
  double depth,
  List<PrintedWord> words,
) {
  final page = layout.pages[index];
  if (!layout.hasText || words.isEmpty) {
    return (
      href: page.href,
      offset: layout.hasText
          ? page.offset
          : (depth.clamp(0, 1) * scanDepth).floor(),
      excerpt: 'Page ${index + 1}',
    );
  }
  final first = depth <= .02
      ? 0
      : math.max(0, words.indexWhere((w) => w.y + w.height > depth));
  return (
    href: page.href,
    offset: first == 0 ? page.offset : words[first].start,
    excerpt: PrintedWord.excerpt(
      words,
      first,
      math.min(first + 11, words.length - 1),
    ),
  );
}
