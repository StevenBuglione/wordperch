import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/glass_tone.dart';
import 'package:wordperch_playground/domain/settling.dart';
import 'package:wordperch_playground/domain/top_veil.dart';

void main() {
  void shows(GlassTone tone, List<(int, int)> seen) {
    for (final (grey, shown) in seen) {
      expect(
        255 * tone.over(grey / 255),
        closeTo(shown, 2.5),
        reason: 'over $grey',
      );
    }
  }

  test('glass over one grey is the grey iOS 27.2 shows', () {
    shows(GlassTone.night, [
      ...[(0, 32), (48, 76), (96, 113)],
      ...[(128, 134), (192, 166), (255, 185)],
    ]);
    shows(GlassTone.day, [
      ...[(0, 133), (48, 157), (96, 180)],
      ...[(128, 195), (192, 225), (255, 253)],
    ]);
    shows(GlassTone.largeNight, [
      ...[(0, 32), (48, 69), (96, 101)],
      ...[(128, 116), (192, 129), (255, 121)],
    ]);
    shows(GlassTone.largeDay, [
      ...[(0, 136), (48, 162), (96, 187)],
      ...[(128, 203), (192, 232), (255, 254)],
    ]);
  });

  test('a brighter page never makes small glass darker', () {
    for (final tone in [GlassTone.night, GlassTone.day]) {
      for (var grey = 0; grey < 255; grey++) {
        expect(
          tone.over((grey + 1) / 255),
          greaterThanOrEqualTo(tone.over(grey / 255)),
          reason: 'at $grey',
        );
      }
    }
  });

  test('a browser that only has a blur gets the same tone on a plain page', () {
    for (final (tone, ground, others) in [
      (GlassTone.night, GlassForm.nightGround, [.25, .5, .75]),
      (GlassTone.largeNight, GlassForm.nightGround, [.25, .5, .75]),
      (GlassTone.day, GlassForm.dayGround, [0.0, .25, .5, .75, 1.0]),
      (GlassTone.largeDay, GlassForm.dayGround, [0.0, .25, .5, .75, 1.0]),
    ]) {
      final plain = tone.plainOn(ground);
      double drawn(double grey) =>
          plain.body + (plain.gain + plain.page) * grey;
      expect(plain.page, inInclusiveRange(0, .5));
      expect(drawn(ground), closeTo(tone.over(ground), .001));
      for (final grey in others) {
        expect(
          drawn(grey),
          closeTo(tone.over(grey), 16 / 255),
          reason: 'at $grey',
        );
      }
    }
  });

  test('a piece changes from small to large glass by its shortest side', () {
    expect(GlassTone.largeness(62), 0);
    expect(GlassTone.largeness(120), 1);
    expect(GlassTone.largeness(92), closeTo(.5, .01));
  });

  test('the fade follows the iPhone from one tone to the other', () {
    final tone = Settling(83)..aim = 253;
    var at = 0.0;
    for (final (time, shown) in [(.1, 144.0), (.2, 206.0), (.333, 239.0)]) {
      while (at < time - .0001) {
        tone.step(1 / 240);
        at += 1 / 240;
      }
      expect(tone.value, closeTo(shown, 6), reason: '$time seconds');
    }
    for (var i = 0; i < 480; i++) {
      tone.step(1 / 240);
    }
    expect(tone.settled, isTrue);
  });

  test('the top fade adapts to the page as the iPhone does', () {
    double behindClock(double grey, TopVeil veil, double page) =>
        255 * veil.over(grey / 255, page: page / 255, share: 1);
    for (final (grey, shown) in [(0.0, 19.0), (128.0, 63.0), (255.0, 183.0)]) {
      expect(
        behindClock(grey, TopVeil.night(grey / 255), 22),
        closeTo(shown, 1.5),
      );
    }
    for (final (grey, light, shown) in [
      (0.0, 0.0, 0.0),
      (128.0, 0.0, 95.0),
      (240.0, 0.0, 178.0),
      (255.0, 1.0, 239.0),
    ]) {
      expect(behindClock(grey, TopVeil.day(light), 240), closeTo(shown, 1.5));
    }
  });

  test('the top fade turns late and turns back later', () {
    var pale = false;
    expect(
      [
        for (final grey in [40.0, 200.0, 230.0, 200.0, 140.0])
          pale = TopVeil.paler(pale: pale, mean: grey / 255),
      ],
      [false, false, true, true, false],
    );
  });

  test('the top fade waits until something is behind the clock', () {
    expect(TopVeil.arrived(4), 0);
    expect(TopVeil.arrived(16), 1);
    expect(TopVeil.share(-20), 1);
    expect(TopVeil.share(TopVeil.below), 0);
  });
}
