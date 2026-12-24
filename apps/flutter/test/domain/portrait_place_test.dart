import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/portrait_place.dart';

void main() {
  test('gives a portrait only the room its picture can fill', () {
    expect(PortraitPlace.of(1200, 1500), PortraitPlace.across);
    expect(PortraitPlace.of(800, 800), PortraitPlace.across);
    expect(PortraitPlace.of(240, 300), PortraitPlace.round);
    expect(PortraitPlace.of(1600, 900), PortraitPlace.round);
    expect(PortraitPlace.of(720, 2000), PortraitPlace.round);
    expect(PortraitPlace.of(90, 120), PortraitPlace.none);
    expect(PortraitPlace.of(0, 0), PortraitPlace.none);
    expect(PortraitPlace.roundSize(404, 648), 132);
    expect(PortraitPlace.roundSize(207, 296), lessThan(100));
    expect(PortraitPlace.roundSize(130, 130), 64);
  });
}
