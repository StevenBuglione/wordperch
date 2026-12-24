import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/cover_check.dart';
import 'package:wordperch_playground/domain/cover_title.dart';

ByteData _picture(int Function(int x, int y) colour) {
  final data = ByteData(96 * 144 * 4);
  for (var i = 0; i < 96 * 144; i++) {
    data.setUint32(i * 4, colour(i % 96, i ~/ 96) << 8 | 0xff);
  }
  return data;
}

CoverVerdict _verdict(int Function(int x, int y) colour) =>
    CoverCheck.read(_picture(colour), 96).verdict;

void main() {
  test('a printed page is not a cover', () {
    expect(
      _verdict(
        (x, y) => x > 12 && x < 84 && y > 12 && y < 130 && y % 6 == 0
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
        (x, y) => x > 38 && x < 58 && y > 60 && y < 80 ? 0xd02020 : 0xffffff,
      ),
      CoverVerdict.cover,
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
