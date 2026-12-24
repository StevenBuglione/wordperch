import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/read_share.dart';

void main() {
  test('a percentage is only shown once it has been read', () {
    expect(readPercent(0), 0);
    expect(readPercent(.776), 77);
    expect(readPercent(.779999), 77);
    expect(readPercent(.78), 78);
    expect(readPercent(.9999), 99);
    expect(readPercent(1), 100);
  });

  test('a whole percentage survives binary rounding', () {
    for (var percent = 0; percent <= 100; percent++) {
      expect(readPercent(percent / 100), percent);
    }
  });

  test('a place outside the chapter stays between the ends', () {
    expect(readPercent(-.2), 0);
    expect(readPercent(1.2), 100);
  });
}
