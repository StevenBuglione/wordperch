import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/picture_check.dart';

void main() {
  const black = [0, 0, 0, 255, 1, 2, 0, 255];
  const orange = [250, 160, 0, 255, 250, 160, 0, 255];
  const nothing = [0, 0, 0, 0, 0, 0, 0, 0];

  test('a picture that came out black or empty was lost', () {
    expect(pictureWasLost(black, orange), isTrue);
    expect(pictureWasLost(nothing, orange), isTrue);
    expect(pictureWasLost(nothing, nothing), isTrue);
  });

  test('a picture that is black itself was not lost', () {
    expect(pictureWasLost(black, black), isFalse);
    expect(pictureWasLost(orange, orange), isFalse);
  });

  test('photos up to 108 megapixels are opened, larger ones are not', () {
    expect(pictureTooLarge(12000, 9000), isFalse);
    expect(pictureTooLarge(16000, 12000), isTrue);
  });
}
