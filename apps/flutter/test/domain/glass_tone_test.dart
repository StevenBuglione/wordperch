import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/glass_tone.dart';
import 'package:wordperch_playground/domain/settling.dart';
import 'package:wordperch_playground/domain/top_veil.dart';

double _over(double grey, {required bool pale, bool large = false}) {
  final tone = GlassTone.behind(grey / 255, pale: pale, large: large);
  return 255 * (tone.body + tone.gain * grey / 255);
}

void main() {
  test('glass over one grey is the grey the iPhone shows', () {
    for (final (grey, dark, light) in [
      (0.0, 19.0, 152.0),
      (72.0, 50.0, 179.0),
      (128.0, 89.0, 205.0),
      (192.0, 103.0, 236.0),
      (255.0, 116.0, 253.0),
    ]) {
      expect(_over(grey, pale: false), closeTo(dark, 1), reason: '$grey');
      expect(_over(grey, pale: true), closeTo(light, 1), reason: '$grey');
    }
    expect(_over(128, pale: false, large: true), closeTo(60, 1));
    expect(_over(128, pale: true, large: true), closeTo(219, 1));
  });

  test('a fade in front does not change what the glass shows', () {
    final plain = GlassTone.behind(.8, pale: false, large: false);
    final veiled = plain.through(.8 - .3);
    expect(
      veiled.body + veiled.gain * .3,
      closeTo(plain.body + plain.gain * .8, .0001),
    );
  });

  test('glass turns late and turns back later', () {
    List<bool> along(GlassSwitch rule, {required bool from}) {
      var pale = from;
      return [
        for (final grey in [40.0, 100.0, 140.0, 200.0, 230.0, 200.0, 140.0])
          pale = rule.next(pale: pale, mean: grey / 255),
      ];
    }

    expect(along(GlassSwitch.night, from: false), [
      ...[false, false, false, false],
      ...[true, true, false],
    ]);
    expect(along(GlassSwitch.day, from: true), [
      ...[false, false],
      ...[true, true, true, true, true],
    ]);
  });

  test('a turn follows the iPhone from one tone to the other', () {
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

  test('the top fade waits until something is behind the clock', () {
    expect(TopVeil.arrived(4), 0);
    expect(TopVeil.arrived(16), 1);
    expect(TopVeil.share(-20), 1);
    expect(TopVeil.share(TopVeil.below), 0);
  });
}
