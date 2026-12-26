import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/cut_words.dart';

const _style = TextStyle(fontSize: 10);

List<String> _rows(String words, double room) {
  final painter = TextPainter(
    text: TextSpan(text: words, style: _style),
    textDirection: TextDirection.ltr,
  )..layout(maxWidth: room);
  final rows = <String>[];
  for (var at = 0; at < words.length;) {
    final row = painter.getLineBoundary(TextPosition(offset: at));
    rows.add(row.textInside(words).trim());
    at = row.end + (row.end == at ? 1 : 0);
  }
  painter.dispose();
  return rows;
}

void main() {
  const said = 'It was not in her nature to question the veracity of a man';

  test('A shortened passage never leaves one word alone at its end', () {
    for (var length = 12; length < said.length; length++) {
      final end = said.lastIndexOf(' ', length);
      final short = '${said.substring(0, end)}…';
      for (var room = 120.0; room < 400; room += 10) {
        final cut = CutWords.cut(short, _style, room: room);
        final rows = _rows(cut, room);
        expect(cut, endsWith('…'));
        if (rows.length > 1) {
          expect(rows.last, contains(' '), reason: '$cut at $room');
        }
      }
    }
  });

  test('Nor does one cut to a number of lines', () {
    for (var room = 120.0; room < 280; room += 10) {
      final cut = CutWords.cut(said, _style, lines: 2, room: room);
      final rows = _rows(cut, room);
      expect(rows.length, lessThanOrEqualTo(2));
      expect(said, startsWith(cut.replaceFirst('…', '')));
      if (rows.length > 1) expect(rows.last, contains(' '), reason: cut);
    }
  });

  test('A whole passage keeps its last word wherever it falls', () {
    const whole = 'She looked at the lantern again.';
    final room = [
      for (var room = 100.0; room < 320; room += 10) room,
    ].firstWhere((room) => !_rows(whole, room).last.contains(' '));
    expect(CutWords.cut(whole, _style, room: room), whole);
  });
}
