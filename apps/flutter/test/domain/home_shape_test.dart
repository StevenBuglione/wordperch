import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/home_shape.dart';

void main() {
  test('the shape of Home is kept as three small numbers', () {
    const shape = HomeShape(catchUp: false, shelves: 9);
    expect(shape.stored, '1,0,3');
    final back = HomeShape.read(shape.stored)!;
    expect((back.book, back.catchUp, back.shelves), (true, false, 3));
    expect(back.empty, isFalse);
  });

  test('a Home without books has an empty shape', () {
    expect(HomeShape.read('0,0,0')!.empty, isTrue);
  });

  test('anything unreadable is ignored', () {
    for (final stored in [null, '', '1', '1,1', '1,1,x', '1,1,-2', '1,1,1,1']) {
      expect(HomeShape.read(stored), isNull, reason: '$stored');
    }
  });
}
