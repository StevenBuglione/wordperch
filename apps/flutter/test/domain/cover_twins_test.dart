import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/cover_twins.dart';

CoverPrint _print(int Function(int x, int y) colour) {
  final data = ByteData(96 * 144 * 4);
  for (var i = 0; i < 96 * 144; i++) {
    data.setUint32(i * 4, colour(i % 96, i ~/ 96) << 8 | 0xff);
  }
  return CoverPrint.read(data, 96);
}

final _device = _print((x, y) => y > 100 ? 0x4080d0 : 0xdcebfd);
final _noisy = _print(
  (x, y) => (y > 100 ? 0x4080d0 : 0xdcebfd) - (x.isEven ? 0x020202 : 0),
);

CoverPrint _template(int title) => _print(
  (x, y) =>
      y > 30 && y < 50 && x > 12 && x < 30 + title * 14 ? 0xffffff : 0x203040,
);

CoverOwner _book(CoverPrint print, String author, [String? series]) =>
    (print: print, author: author, series: series);

void main() {
  test('one picture on three strangers’ books belongs to none of them', () {
    expect(
      borrowedCovers([
        _book(_device, 'Virgil'),
        _book(_template(1), 'Ada Wren'),
        _book(_noisy, 'Voltaire'),
        _book(_device, 'Marcus Aurelius'),
      ]),
      {0, 2, 3},
    );
  });

  test('editions and volumes may share a picture', () {
    expect(
      borrowedCovers([
        for (var i = 0; i < 5; i++) _book(_device, 'Mae Linden'),
      ]),
      isEmpty,
    );
    expect(
      borrowedCovers([
        for (final author in ['A', 'B', 'C', 'D'])
          _book(_device, author, 'Collected Tales'),
      ]),
      isEmpty,
    );
  });

  test('a publisher’s template with other words stays', () {
    expect(
      borrowedCovers([
        for (var i = 0; i < 5; i++) _book(_template(i), 'Writer $i'),
      ]),
      isEmpty,
    );
  });
}
