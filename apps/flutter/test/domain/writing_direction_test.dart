import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/writing_direction.dart';

void main() {
  test('A book reads the way most of its letters do', () {
    const right = WritingDirection.rightToLeft;
    expect(right('The old iron key was still cold.'), isFalse);
    expect(right('המפתח הישן היה עדיין קר.'), isTrue);
    expect(right('كان المفتاح القديم لا يزال باردا.'), isTrue);
    expect(right('She wrote שלום at the top of the page.'), isFalse);
    expect(right('הוא קרא את Moby Dick כל הלילה בחדר הקטן'), isTrue);
    expect(right('Старый ключ был ещё холодным.'), isFalse);
    expect(right('古い鍵はまだ冷たかった。'), isFalse);
    expect(right(''), isFalse);
    expect(right('1984 — * * *'), isFalse);
  });
}
