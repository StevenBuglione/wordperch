import 'dart:math' as math;

import 'sentences.dart';
import 'text_anchor.dart';

const listenRates = [.8, 1.0, 1.2, 1.5, 1.8];
double listenRate(double? kept) => listenRates.contains(kept) ? kept! : 1;
const listenTimers = [0, -1, 15, 30, 60];

final _small = RegExp(r'[—–-]?\p{Ll}', unicode: true);

bool _goesOn(String chapter, int from, RegExpMatch end) =>
    !end[1]!.contains('\n') &&
    end.end < chapter.length &&
    (_small.matchAsPrefix(chapter, end.end) != null ||
        endsShortened(chapter.substring(from, end.end - end[1]!.length)));

List<ReadRange> utterances(String chapter) {
  final out = <ReadRange>[];
  void add(int start, int end) {
    final raw = chapter.substring(start, end);
    final text = raw.trim();
    if (text.isEmpty) return;
    final base = start + raw.length - raw.trimLeft().length;
    int from = 0;
    while (from < text.length) {
      int to = math.min(text.length, from + 600);
      if (to < text.length) {
        final space = text.lastIndexOf(' ', to);
        if (space > from) to = space;
        if (!validOffsets(text, from, to)) to--;
      }
      final length = text.substring(from, to).trimRight().length;
      if (length > 0) out.add((start: base + from, end: base + from + length));
      from = to;
      while (from < text.length && text[from] == ' ') {
        from++;
      }
    }
  }

  int at = 0;
  final breaks = RegExp(r'''[.!?…]["”’»)\]]?(\s+)|\n+''');
  for (final m in breaks.allMatches(chapter)) {
    final space = m[1];
    if (space != null && _goesOn(chapter, at, m)) continue;
    add(at, space == null ? m.start : m.end - space.length);
    at = m.end;
  }
  add(at, chapter.length);
  return out;
}

class NarrationTrack {
  NarrationTrack(this.text)
    : sentences = utterances(text),
      words = RegExp(
        r'\S+',
      ).allMatches(text).map((m) => (start: m.start, end: m.end)).toList();
  final String text;
  final List<ReadRange> sentences, words;

  int _index(List<ReadRange> ranges, int offset) {
    int a = 0, b = ranges.length;
    while (a < b) {
      final mid = (a + b) ~/ 2;
      if (ranges[mid].end <= offset) {
        a = mid + 1;
      } else {
        b = mid;
      }
    }
    return a;
  }

  int sentence(int offset) => _index(sentences, offset);

  ReadRange? rest(int offset) {
    final index = sentence(offset);
    if (index >= sentences.length) return null;
    final range = sentences[index];
    return (start: offset.clamp(range.start, range.end), end: range.end);
  }

  int word(int offset) => _index(words, offset);
  double fraction(int offset) =>
      words.isEmpty ? 0 : word(offset) / words.length;
  int target(double fraction) => words.isEmpty
      ? 0
      : words[(fraction * words.length).floor().clamp(0, words.length - 1)]
            .start;
}

String spokenClock(Duration time, double rate) {
  final seconds =
      (time.inMicroseconds / (Duration.microsecondsPerSecond * rate)).floor();
  return '${seconds ~/ 60}:${(seconds % 60).toString().padLeft(2, '0')}';
}
