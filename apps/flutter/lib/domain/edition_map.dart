import 'dart:math' as math;

typedef Place = ({String file, int at});
typedef LocatedRange = ({String file, int start, int end});

/// Only reattach to the nearest exact quote in the original resource, or
/// to a single exact match across all resources. Leave ambiguity to the reader.
class EditionMap {
  const EditionMap(this.texts);
  final Map<String, String> texts;
  Iterable<int> _occurrences(String text, String quote) sync* {
    for (var i = text.indexOf(quote); i >= 0; i = text.indexOf(quote, i + 1)) {
      yield i;
    }
  }

  Place? locate(String href, int start, String quote) {
    if (quote.trim().isEmpty) return null;
    final same = texts[href];
    Place? result;
    if (same != null) {
      for (final at in _occurrences(same, quote)) {
        if (result == null || (at - start).abs() < (result.at - start).abs()) {
          result = (file: href, at: at);
        }
      }
      if (result != null) return result;
    }
    for (final item in texts.entries) {
      for (final at in _occurrences(item.value, quote)) {
        if (result != null) return null;
        result = (file: item.key, at: at);
      }
    }
    return result;
  }

  Place? place(String old, String href, int offset, {bool before = false}) {
    if (offset < (before ? 1 : 0) || offset > old.length) return null;
    if (!before && offset == old.length) {
      final same = texts[href];
      return same == null ? null : (file: href, at: same.length);
    }
    for (final length in [160, 60, 24]) {
      var start = before ? math.max(0, offset - length) : offset;
      var end = before ? offset : math.min(old.length, offset + length);
      if (before) {
        final boundary = old.lastIndexOf('\n', offset - 1);
        if (boundary >= start && offset - boundary - 1 >= 16) {
          start = boundary + 1;
        }
      } else {
        final boundary = old.indexOf('\n', offset);
        if (boundary >= offset + 16 && boundary < end) end = boundary;
      }
      final needle = old.substring(start, end);
      if (needle.length < math.min(16, before ? offset : old.length - offset)) {
        continue;
      }
      final found = locate(href, start, needle);
      if (found != null) {
        return (file: found.file, at: found.at + (before ? needle.length : 0));
      }
    }
    return null;
  }

  LocatedRange? range(String old, String href, int start, int end) {
    if (start < 0 || end <= start || end > old.length) return null;
    final a = place(old, href, start), b = place(old, href, end, before: true);
    if (a == null || b == null || a.file != b.file || a.at >= b.at) return null;
    return (file: a.file, start: a.at, end: b.at);
  }

  static String? heading(String text) {
    for (final row in text.split(RegExp('[\\r\\n]'))) {
      final trimmed = row.trim();
      if (trimmed.isNotEmpty) {
        return trimmed.substring(0, math.min(trimmed.length, 120));
      }
    }
    return null;
  }

  String? section(String old) {
    final title = heading(old);
    if (title == null) return null;
    return texts.keys.where((k) => heading(texts[k]!) == title).singleOrNull;
  }
}
