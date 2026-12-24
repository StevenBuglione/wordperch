import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/answer_table.dart';

List<List<Object?>> read(List<String> heads, List<List<String>> rows) => [
  for (final group in readableTable(heads, rows, (cell) => cell))
    [
      group.name,
      [
        for (final entry in group.entries)
          entry
              .map((line) => '${line.label ?? '-'}: ${line.value}')
              .join(' / '),
      ],
    ],
];

void main() {
  test('a wide table becomes a heading with labelled lines', () {
    expect(
      read(
        ['Who', 'Role', 'First seen'],
        [
          ['Mara', 'Keeper', 'Chapter 1'],
          ['Jory', '', 'Chapter 2'],
        ],
      ),
      [
        [
          'Mara',
          ['Role: Keeper / First seen: Chapter 1'],
        ],
        [
          'Jory',
          ['First seen: Chapter 2'],
        ],
      ],
    );
  });

  test('two columns keep a name, a description and its spoken label', () {
    expect(
      read(
        ['Place', 'What happens'],
        [
          ['Bridge', 'It falls'],
        ],
      ),
      [
        [
          'Bridge',
          ['What happens: It falls'],
        ],
      ],
    );
  });

  test('an empty first cell continues the group above it', () {
    expect(
      read(
        ['House', 'Who'],
        [
          ['North', 'Mara'],
          ['', 'Jory'],
          ['  ', ''],
          ['South', 'Vane'],
        ],
      ),
      [
        [
          'North',
          ['Who: Mara', 'Who: Jory'],
        ],
        [
          'South',
          ['Who: Vane'],
        ],
      ],
    );
    expect(
      read(
        ['House', 'Who'],
        [
          ['', 'Mara'],
          ['', 'Jory'],
        ],
      ),
      [
        [
          null,
          ['Who: Mara', 'Who: Jory'],
        ],
      ],
    );
  });

  test('uneven rows, one column and missing labels are kept', () {
    expect(
      read(
        ['Who', ''],
        [
          ['Mara', 'Keeper', 'Extra'],
          ['Jory'],
        ],
      ),
      [
        [
          'Mara',
          ['-: Keeper / -: Extra'],
        ],
        ['Jory', <String>[]],
      ],
    );
    expect(
      read(
        ['Clues'],
        [
          ['A key'],
          ['A map'],
        ],
      ),
      [
        [
          null,
          ['Clues: A key', 'Clues: A map'],
        ],
      ],
    );
    expect(read(['Who', 'Role'], []), isEmpty);
  });

  test('a table fits only with its gaps', () {
    expect(tableFits([100, 100], gap: 20, room: 220), isTrue);
    expect(tableFits([100, 100], gap: 20, room: 219), isFalse);
  });

  test('an arriving table waits until its first row is whole', () {
    const words = 'Here they are:';
    const head = '| Who | Role |';
    const rule = '| --- | --- |';
    const row = '| Mara | Keeper of the lamp |';
    String at(List<String> lines) => settledAnswer(lines.join('\n'));
    for (final part in [
      [words, '', '|'],
      [words, '', head],
      [words, '', head, rule],
      [words, '', head, rule, '| Mara | Keeper'],
      [words, '', head, rule, row],
    ]) {
      expect(at(part), words, reason: '$part');
    }
    final whole = [words, '', head, rule, row, '| Jory'];
    expect(at(whole), whole.join('\n'));
    final after = [words, '', head, rule, row, '', 'That is all.'];
    expect(at(after), after.join('\n'));
    expect(at(['Who | Role', '--- | ---']), isEmpty);
    expect(at([words, 'yes | no']), '$words\nyes | no');
    expect(at([words, '']), '$words\n');
    expect(settledAnswer(''), isEmpty);
  });

  test('the first letter decides which way an answer reads', () {
    expect(readsRightToLeft('**שלום** Mara'), isTrue);
    expect(readsRightToLeft('1. مرحبا'), isTrue);
    expect(readsRightToLeft('Mara שלום'), isFalse);
    expect(readsRightToLeft('12 — 14'), isFalse);
  });
}
