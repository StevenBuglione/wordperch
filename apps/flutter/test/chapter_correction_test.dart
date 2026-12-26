import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/chapter_correction.dart';
import 'package:wordperch_playground/domain/recording.dart';

void main() {
  final recording = Recording(
    [60000, 40000],
    [
      (title: 'Dawn', part: 0, start: 0, end: 20000),
      (title: 'Noon', part: 0, start: 20000, end: 60000),
      (title: 'Dusk', part: 1, start: 0, end: null),
    ],
  );

  List<int> starts(int part, int at) => [
    for (var i = 0; i < 3; i++)
      if (chapterCanStart(recording, i, (part: part, at: at))) i,
  ];

  test('a chapter can start between the one before it and its own end', () {
    expect(starts(0, 30000), [1]);
    expect(starts(0, 5000), [1]);
    expect(starts(0, 20000), isEmpty);
    expect(starts(0, 0), isEmpty);
    expect(starts(0, 60000), isEmpty);
    expect(starts(1, 5000), isEmpty);
  });

  test('the only chapter of a file stays', () {
    expect(
      [for (var i = 0; i < 4; i++) chapterCanGo(recording, i)],
      [true, true, false, false],
    );
  });
}
