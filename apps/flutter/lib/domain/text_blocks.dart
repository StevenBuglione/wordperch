import 'text_anchor.dart';

enum BlockKind { prose, heading, epigraph, ornament, line }

typedef MarkedRange = ({int start, int end, String kind, int level});

class TextBlock {
  const TextBlock(this.start, this.end, this.kind, {this.level = 0});
  final int start, end, level;
  final BlockKind kind;

  bool get centered => kind == BlockKind.heading || kind == BlockKind.ornament;
}

class TextBlocks {
  TextBlocks(this.source, Iterable<MarkedRange> marks)
    : all = List.unmodifiable(_read(source, marks));

  static final _between = RegExp(r'\n\s*\n');
  static final _letter = RegExp(r'[\p{L}\p{N}]', unicode: true);
  static final _finished = RegExp(r'[.!?…:]["”’»)\]]*$');
  static const _shortLine = 60;

  final String source;
  final List<TextBlock> all;

  int indexAt(int offset) {
    var low = 0, high = all.length;
    while (low < high) {
      final middle = (low + high) ~/ 2;
      if (all[middle].start <= offset) {
        low = middle + 1;
      } else {
        high = middle;
      }
    }
    return low - 1;
  }

  bool opensSection(int index) {
    if (index <= 0) return true;
    final before = all[index - 1].kind;
    if (before == BlockKind.line) {
      return all.take(index).every((b) => b.kind == BlockKind.line);
    }
    return before != BlockKind.prose;
  }

  int pastGap(int offset) {
    final index = indexAt(offset);
    if (index < 0) return all.isEmpty ? offset : all.first.start;
    if (offset < all[index].end || index + 1 >= all.length) return offset;
    return all[index + 1].start;
  }

  static List<TextBlock> _read(String source, Iterable<MarkedRange> marks) {
    final named = marks
        .where((m) => m.kind == 'heading' || m.kind == 'epigraph')
        .toList();
    final ranges = <ReadRange>[];
    var from = 0;
    for (final gap in _between.allMatches(source)) {
      if (gap.start > from) ranges.add((start: from, end: gap.start));
      from = gap.end;
    }
    if (from < source.length) ranges.add((start: from, end: source.length));
    final blocks = <TextBlock>[];
    for (final range in ranges) {
      final mark = named
          .where((m) => m.start < range.end && m.end > range.start)
          .firstOrNull;
      blocks.add(
        TextBlock(range.start, range.end, switch (mark?.kind) {
          'heading' => BlockKind.heading,
          'epigraph' => BlockKind.epigraph,
          _ when _ornamental(source, range) => BlockKind.ornament,
          _ => BlockKind.prose,
        }, level: mark?.level ?? 0),
      );
    }
    return _setLines(source, blocks);
  }

  static bool _ornamental(String source, ReadRange range) =>
      range.end - range.start <= 24 &&
      !_letter.hasMatch(source.substring(range.start, range.end));

  static List<TextBlock> _setLines(String source, List<TextBlock> blocks) {
    String words(int i) =>
        source.substring(blocks[i].start, blocks[i].end).trim();
    bool open(int i) {
      final block = blocks[i], text = words(i);
      return block.kind == BlockKind.prose &&
          text.length <= _shortLine &&
          !_finished.hasMatch(text) &&
          !_spoken.hasMatch(text);
    }

    bool closes(int i) =>
        i < blocks.length &&
        blocks[i].kind == BlockKind.prose &&
        words(i).length <= _shortLine &&
        !_spoken.hasMatch(words(i)) &&
        (_carriesOn.hasMatch(words(i - 1)) || _lowercase.hasMatch(words(i)));

    final result = [...blocks];
    for (var i = 0; i < blocks.length;) {
      var next = i;
      while (next < blocks.length && open(next)) {
        next++;
      }
      if (next == i) {
        i++;
        continue;
      }
      if (next - i > 1 && closes(next)) next++;
      final opener = i == 0 && next == 1;
      final signed = next - i == 2 && words(i).endsWith(',');
      if (opener || signed || next - i > 2) {
        for (var j = i; j < next; j++) {
          result[j] = TextBlock(blocks[j].start, blocks[j].end, BlockKind.line);
        }
      }
      i = next;
    }
    return result;
  }

  static final _spoken = RegExp(r'^[“"‘\u0027«—–-]');
  static final _carriesOn = RegExp(r'[,;:]$');
  static final _lowercase = RegExp(r'^\p{Ll}', unicode: true);
}
