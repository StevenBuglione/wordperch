import 'dart:math';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/opening_order.dart';

void main() {
  const all = ['words', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'];

  List<String> visits(int count, int seed) {
    final random = Random(seed);
    String? saved;
    return [
      for (var i = 0; i < count; i++)
        () {
          final order = OpeningOrder.read(saved, all).next(all, random);
          saved = order.stored;
          return order.shown!;
        }(),
    ];
  }

  test('the first visit on a device is always the first opening', () {
    for (var seed = 0; seed < 40; seed++) {
      expect(visits(1, seed).single, 'words');
    }
  });

  test('nothing repeats until every opening has been seen', () {
    for (var seed = 0; seed < 200; seed++) {
      final seen = visits(45, seed);
      for (var round = 0; round < 45; round += 9) {
        expect(seen.skip(round).take(9).toSet(), all.toSet(), reason: '$seed');
      }
      for (var i = 1; i < seen.length; i++) {
        expect(seen[i], isNot(seen[i - 1]), reason: '$seed at $i');
      }
    }
  });

  test('the order differs from one device to the next', () {
    expect({
      for (var seed = 0; seed < 20; seed++) visits(9, seed).join(),
    }, hasLength(greaterThan(15)));
  });

  test('a removed opening is skipped and a new one joins the next round', () {
    final order = OpeningOrder.read('words,gone,c,c', all);
    expect(order.waiting, ['c']);
    expect(OpeningOrder.read('gone', all).shown, isNull);
    final random = Random(1), more = [...all, 'tenth'];
    final after = OpeningOrder.read('i', more).next(more, random);
    expect({after.shown, ...after.waiting}, more.toSet());
  });
}
