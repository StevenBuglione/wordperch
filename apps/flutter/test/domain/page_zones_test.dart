import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/page_zones.dart';

void main() {
  test('The right turns ahead, the left turns back, the middle does not', () {
    PageZone at(double share) => PageZone.at(share, mirrored: false);
    expect([0.0, .24].map(at), everyElement(PageZone.previous));
    expect([.26, .5, .59].map(at), everyElement(PageZone.middle));
    expect([.61, 1.0].map(at), everyElement(PageZone.next));
  });

  test('A book read from right to left has them the other way round', () {
    PageZone at(double share) => PageZone.at(share, mirrored: true);
    expect([0.0, .39].map(at), everyElement(PageZone.next));
    expect([.41, .5, .74].map(at), everyElement(PageZone.middle));
    expect([.76, 1.0].map(at), everyElement(PageZone.previous));
  });
}
