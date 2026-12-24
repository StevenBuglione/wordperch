import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/cover_check.dart';
import 'package:wordperch_playground/domain/cover_title.dart';

ByteData _picture(int Function(int x, int y) colour) {
  final data = ByteData(192 * 288 * 4);
  for (var i = 0; i < 192 * 288; i++) {
    data.setUint32(i * 4, colour(i % 192, i ~/ 192) << 8 | 0xff);
  }
  return data;
}

CoverVerdict _verdict(int Function(int x, int y) colour) =>
    CoverCheck.read(_picture(colour), 192).verdict;

void main() {
  test('a page of running text is not a cover', () {
    expect(
      _verdict(
        (x, y) => x > 24 && x < 168 && y > 24 && y < 260 && y % 9 < 3
            ? 0x444444
            : 0xfdfdfb,
      ),
      CoverVerdict.printedPage,
    );
  });

  test('an empty white picture is blank', () {
    expect(_verdict((_, _) => 0xffffff), CoverVerdict.blank);
  });

  test('a white cover with a small coloured mark stays', () {
    expect(
      _verdict(
        (x, y) => x > 76 && x < 116 && y > 120 && y < 160 ? 0xd02020 : 0xffffff,
      ),
      CoverVerdict.cover,
    );
  });

  test('a white cover with only a title stays', () {
    expect(
      _verdict(
        (x, y) => x > 40 && x < 150 && (y > 80 && y < 104 || y > 240 && y < 248)
            ? 0x111111
            : 0xffffff,
      ),
      CoverVerdict.plain,
    );
  });

  test('a dark cover stays', () {
    expect(_verdict((_, _) => 0x202428), CoverVerdict.cover);
  });

  test('a long title ends at its first break', () {
    expect(coverTitle('Dracula'), 'Dracula');
    expect(
      coverTitle('The Voyage Out to the Farthest Islands, Being an Account'),
      'The Voyage Out to the Farthest Islands',
    );
  });
}
