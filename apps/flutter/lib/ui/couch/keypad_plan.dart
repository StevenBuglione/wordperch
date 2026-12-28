import 'package:collection/collection.dart';
import 'package:flutter/widgets.dart';

enum KeypadAct { letters, numbers, write, space, erase, clear }

@immutable
class KeypadCap {
  const KeypadCap(this.act, this.name, this.row, this.column, this.place);
  final KeypadAct act;
  final String name;
  final int row;
  final double column;
  final Rect place;

  @override
  bool operator ==(Object other) =>
      other is KeypadCap &&
      other.act == act &&
      other.name == name &&
      other.row == row;

  @override
  int get hashCode => Object.hash(act, name, row);
}

class KeypadPlan {
  factory KeypadPlan({required bool digits, String letters = plain}) {
    final rows = digits
        ? _numbers
        : [for (final row in letters.characters.slices(_across)) row.join()];
    return KeypadPlan._([
      [
        const KeypadCap(
          KeypadAct.letters,
          'abc',
          0,
          1,
          Rect.fromLTWH(9, 7, 208, 52),
        ),
        const KeypadCap(
          KeypadAct.numbers,
          '123',
          0,
          4,
          Rect.fromLTWH(217, 7, 208, 52),
        ),
      ],
      for (final (i, row) in rows.indexed)
        [
          for (final (j, letter) in row.characters.indexed)
            KeypadCap(
              KeypadAct.write,
              letter,
              i + 1,
              j.toDouble(),
              Rect.fromLTWH(j * 73, 84 + i * 77, 68, 72),
            ),
        ],
      [
        for (final (i, (act, left, width)) in const [
          (KeypadAct.space, -4.0, 160.0),
          (KeypadAct.erase, 160.0, 110.0),
          (KeypadAct.clear, 274.0, 160.0),
        ].indexed)
          KeypadCap(
            act,
            '',
            rows.length + 1,
            i * 2 + .5,
            Rect.fromLTWH(left, 464, width, 60),
          ),
      ],
    ]);
  }

  const KeypadPlan._(this._rows);
  final List<List<KeypadCap>> _rows;

  static const plain = 'abcdefghijklmnopqrstuvwxyz';
  static const _across = 6;
  static const _numbers = ['123456', '7890.,', "-'&/+#", '!?:;()', '@%*=_"'];

  Iterable<KeypadCap> get caps => _rows.expand((row) => row);
  KeypadCap get first => _rows[1].first;
  bool edge(KeypadCap cap) => _rows[cap.row].first == cap;

  KeypadCap? beside(KeypadCap cap, {required bool right}) {
    final row = _rows[cap.row];
    final next = row.indexOf(cap) + (right ? 1 : -1);
    return next < 0 || next >= row.length ? null : row[next];
  }

  KeypadCap? beyond(
    KeypadCap cap,
    double line, {
    required bool down,
    required bool digits,
  }) {
    var row = cap.row + (down ? 1 : -1);
    while (row >= 0 && row < _rows.length) {
      if (row == 0) return _rows[0][digits ? 1 : 0];
      final near = _rows[row].reduce(
        (a, b) => (b.column - line).abs() < (a.column - line).abs() ? b : a,
      );
      if ((near.column - line).abs() < 1) return near;
      row += down ? 1 : -1;
    }
    return null;
  }
}
