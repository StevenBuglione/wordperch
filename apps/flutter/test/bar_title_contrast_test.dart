import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/glass_tone.dart';
import 'package:wordperch_playground/domain/top_veil.dart';
import 'package:wordperch_playground/ui/tones.dart';

double _contrast(Color a, Color b) {
  final (one, two) = (a.computeLuminance() + .05, b.computeLuminance() + .05);
  return one > two ? one / two : two / one;
}

Color _behind(TopVeil veil, Color content, Color page) {
  double mix(double grey, double page) => veil.over(grey, page: page, share: 1);
  return Color.from(
    alpha: 1,
    red: mix(content.r, page.r),
    green: mix(content.g, page.g),
    blue: mix(content.b, page.b),
  );
}

void main() {
  for (final (tones, veil, ink, worst) in [
    (Tones.paper, TopVeil.day, Colors.black, Colors.black),
    (Tones.phoneDark, TopVeil.night, Colors.white, Colors.white),
  ]) {
    test('a bar title can be read over anything in ${tones.name}', () {
      expect(tones.barInk, ink);
      for (var grey = 0; grey < 256; grey++) {
        final behind = _behind(
          veil,
          Color.fromARGB(255, grey, grey, grey),
          tones.canvas,
        );
        expect(_contrast(ink, behind), greaterThan(4.5), reason: 'over $grey');
      }
      final least = _contrast(ink, _behind(veil, worst, tones.canvas));
      printOnFailure('$least');
      expect(least, closeTo(tones == Tones.paper ? 5 : 4.8, .15));
    });
  }

  for (final (name, glass) in [
    ('small', GlassTone.day),
    ('large', GlassTone.largeDay),
  ]) {
    test('quiet words can be read on $name light glass over anything', () {
      Color on(double page) {
        final seen = glass.over(page);
        return Color.from(alpha: 1, red: seen, green: seen, blue: seen);
      }

      for (var grey = 0; grey < 256; grey++) {
        final behind = on(grey / 255);
        final ink = Color.alphaBlend(quietOnPaper, behind);
        expect(_contrast(ink, behind), greaterThan(4.5), reason: 'over $grey');
      }
      final onWhite = Color.alphaBlend(quietOnPaper, on(1));
      expect(onWhite.r * 255, closeTo(56, 2));
    });
  }
}
