import 'package:characters/characters.dart' show StringCharacters;

typedef FocusPiece = ({int start, int end, String text});

class FocusLine {
  FocusLine(this.text, {bool Function(String)? fits}) {
    final measured = <String, bool>{};
    bool accepts(String part) => measured.putIfAbsent(part, () => fits!(part));
    for (final match in RegExp(r'\S+').allMatches(text)) {
      final value = match[0]!;
      if (fits != null && !accepts(value)) {
        final parts = _split(match.start, value, accepts);
        if (parts != null) {
          _pieces.addAll(parts);
          continue;
        }
      }
      _pieces.add((start: match.start, end: match.end, text: value));
    }
  }
  final String text;
  final _pieces = <FocusPiece>[];
  int get length => _pieces.length;
  FocusPiece operator [](int i) => _pieces[i];

  static List<FocusPiece>? _split(
    int start,
    String word,
    bool Function(String) fits,
  ) {
    final breaks = <int>{0};
    var cursor = 0;
    for (final glyph in word.characters) {
      cursor += glyph.length;
      breaks.add(cursor);
    }
    int previous = word.length;
    for (var n = 2; n <= 2 || n <= word.length ~/ 3; n++) {
      final width = (word.length / n).ceil();
      if (width == previous) continue;
      previous = width;
      final result = <FocusPiece>[];
      var at = start;
      var i = 0;
      while (i < word.length) {
        var end = (i + width).clamp(0, word.length);
        while (!breaks.contains(end)) {
          end++;
        }
        final part = word.substring(i, end);
        i = end;
        final visible = end < word.length ? '$part-' : part;
        if (!fits(visible)) break;
        result.add((start: at, end: at + part.length, text: visible));
        at += part.length;
        if (end == word.length) return result;
      }
    }
    return null;
  }

  int wordAt(int offset) {
    var a = 0, b = length;
    while (a < b) {
      final mid = (a + b) ~/ 2;
      if (this[mid].end <= offset) {
        a = mid + 1;
      } else {
        b = mid;
      }
    }
    return a == length && a > 0 ? a - 1 : a;
  }

  static final _suffix = RegExp(r'''['"’”)]+$''');
  static final _end = RegExp(r'[.!?]$');
  String _trim(int i) => this[i].text.replaceFirst(_suffix, '');
  bool _ends(int i) => _end.hasMatch(_trim(i));
  int sentenceStart(int i) {
    while (i > 0 && !_ends(i - 1)) {
      i--;
    }
    return i;
  }

  int previous(int i) {
    final first = sentenceStart(i);
    return i - first < 3 && first > 0 ? sentenceStart(first - 1) : first;
  }

  int next(int i) {
    var end = i;
    while (end < length && end - i < 60) {
      if (_ends(end++)) break;
    }
    return end;
  }

  String context(int i) {
    final first = sentenceStart(i);
    return sample(first, next(i) - first).characters.take(240).toString();
  }

  String sample(int i, int count) => _pieces
      .getRange(i, (i + count).clamp(i, length))
      .map((p) => p.text)
      .join(' ');

  int _tenths(int end) {
    final last = _trim(end - 1);
    if (_end.hasMatch(last)) return 20;
    if (last.endsWith(',') || last.endsWith(';')) return 15;
    return last.length > 8 ? 13 : 10;
  }

  Duration delay(int i, int end, int wpm, {required bool linger}) {
    final factor = linger ? _tenths(end) / 10 : 1.0;
    return Duration(milliseconds: (60000 / wpm * (end - i) * factor).floor());
  }

  int _stride = 0;
  List<int> _weights = const [];
  Duration timeLeft(int index, int count, int wpm, {required bool linger}) {
    assert(count > 0 && wpm > 0);
    if (index >= length) return Duration.zero;
    if (linger && count != _stride) {
      _stride = count;
      _weights = List.filled(length + 1, 0);
      for (var i = length - 1; i >= 0; i--) {
        final end = (i + count).clamp(i, length);
        _weights[i] = _weights[end] + (end - i) * _tenths(end);
      }
    }
    final weight = linger ? _weights[index] : (length - index) * 10;
    return Duration(milliseconds: (weight * 6000 / wpm).round());
  }
}

int focusPivotIndex(int length) => switch (length) {
  <= 1 => 0,
  <= 5 => 1,
  <= 9 => 2,
  <= 13 => 3,
  _ => 4,
};

({int start, int end}) focusPivot(String word) {
  final target = focusPivotIndex(word.length);
  var start = 0;
  for (final glyph in word.characters) {
    final end = start + glyph.length;
    if (target < end) return (start: start, end: end);
    start = end;
  }
  return (start: 0, end: 0);
}
