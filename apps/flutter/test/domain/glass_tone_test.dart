import 'dart:math' as math;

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

  test(
    'Increase Contrast and Reduce Transparency show the greys of iOS 27.2',
    () {
      const pages = [0, 72, 128, 192, 255];
      void near(GlassTone tone, List<int> shown) {
        for (final (i, page) in pages.indexed) {
          expect(255 * tone.over(page / 255), closeTo(shown[i], 2));
        }
      }

      near(GlassTone.contrastNight, [28, 35, 40, 44, 46]);
      near(GlassTone.contrastDay, [185, 205, 221, 238, 255]);
      near(GlassTone.largeContrastNight, [30, 45, 55, 65, 75]);
      near(GlassTone.largeContrastDay, [191, 212, 227, 242, 255]);
      near(GlassTone.solidNight, [20, 20, 20, 20, 20]);
      near(GlassTone.solidDay, [250, 252, 253, 255, 255]);
      near(GlassTone.largeSolidNight, [20, 20, 20, 20, 20]);
      near(GlassTone.largeSolidDay, [250, 252, 253, 255, 255]);
    },
  );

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

  List<double> blurred(PlainGlass plain, List<double> page) {
    final seen = [
      for (final part in page) plain.curved ? PlainGlass.lift(part) : part,
    ];
    final grey = greyOf(seen[0], seen[1], seen[2]);
    return [
      for (var i = 0; i < 3; i++)
        (plain.body +
                plain.gain * grey +
                plain.color * (seen[i] - grey) +
                plain.page * page[i])
            .clamp(0.0, 1.0),
    ];
  }

  test('a browser that only has a blur gets the same tone on a plain page', () {
    for (final (tone, ground, far) in [
      (GlassTone.night, GlassForm.nightGround, 1.0),
      (GlassTone.largeNight, GlassForm.nightGround, 1.0),
      (GlassTone.day, GlassForm.dayGround, 0.0),
      (GlassTone.largeDay, GlassForm.dayGround, 0.0),
    ]) {
      final plain = tone.plainOn(ground);
      double drawn(double grey) => blurred(plain, [grey, grey, grey]).first;
      expect(plain.page, inInclusiveRange(0, .5));
      expect(drawn(ground), closeTo(tone.over(ground), .001));
      expect(drawn(far), closeTo(tone.over(far), .001));
      for (final grey in [.25, .5, .75]) {
        expect(
          drawn(grey),
          closeTo(tone.over(grey), 28 / 255),
          reason: 'at $grey',
        );
      }
    }
  });

  test('white words stay readable on a blurred night menu', () {
    final plain = GlassTone.largeNight.plainOn(
      GlassForm.nightGround,
      words: true,
    );
    const parts = [0.0, .25, .5, .75, 1.0];
    for (final red in parts) {
      for (final green in parts) {
        for (final blue in parts) {
          final [r, g, b] = [
            for (final part in blurred(plain, [red, green, blue]))
              part <= .04045
                  ? part / 12.92
                  : math.pow((part + .055) / 1.055, 2.4).toDouble(),
          ];
          expect(
            1.05 / (greyOf(r, g, b) + .05),
            greaterThanOrEqualTo(4.5),
            reason: 'over $red $green $blue',
          );
        }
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
