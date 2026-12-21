import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/access_scope.dart';
import 'package:wordperch_playground/ui/cover_colors.dart';
import 'package:wordperch_playground/ui/cover_wash.dart';

CoverColors sample(List<int> pixels) {
  final data = ByteData(4 * pixels.length);
  for (final (i, pixel) in pixels.indexed) {
    data.setUint32(i * 4, pixel);
  }
  return CoverColors.fromPixels(data);
}

void main() {
  test(
    'Separate lights survive opposing jacket colors and transparent edges',
    () {
      final colors = sample([
        ...List.filled(30, 0x00ff0000),
        ...List.filled(10, 0x0b526cff),
        ...List.filled(3, 0xffac22ff),
      ]);
      expect(colors.primary.hue, inInclusiveRange(190, 205));
      expect(colors.accent.hue, inInclusiveRange(32, 42));
      expect(colors.primary.saturation, greaterThan(.55));
      expect(colors.accent.saturation, greaterThan(.55));
    },
  );

  test('Similar coverage keeps the deep tone behind controls', () {
    for (final count in [4, 6]) {
      final colors = sample([
        ...List.filled(5, 0x064762ff),
        ...List.filled(count, 0xf2b44fff),
      ]);
      expect(colors.primary.hue, inInclusiveRange(190, 205));
      expect(colors.accent.hue, inInclusiveRange(32, 42));
    }
  });

  test('Monochrome stays neutral and reds wrap through zero', () {
    for (final rgba in [
      <int>[],
      [0xaabbcc00],
      [0x111111ff, 0xeeeeeeff],
    ]) {
      final colors = sample(rgba);
      expect(colors.primary.saturation, 0);
      expect(colors.accent.saturation, 0);
    }
    final reds = sample([0xdf0010ff, 0xdf1000ff]);
    expect(reds.primary.hue, anyOf(lessThan(3), greaterThan(357)));
    expect(reds.accent.hue, reds.primary.hue);
  });

  testWidgets('Book light scrolls above a stable dark chapter tint', (t) async {
    final scroll = ScrollController();
    addTearDown(scroll.dispose);
    const page = Key('paper');
    const wash = Key('jacket');
    Future<void> render(int rgb, {bool reduced = false}) async {
      await t.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: MediaQuery(
            data: MediaQueryData(disableAnimations: reduced),
            child: Stack(
              fit: StackFit.expand,
              children: [
                CoverWash(
                  key: page,
                  colors: sample([rgb]),
                  playing: false,
                  immersive: false,
                  dim: .08,
                  detailsScroll: scroll,
                  child: const SizedBox.expand(key: wash),
                ),
                SingleChildScrollView(
                  controller: scroll,
                  child: const SizedBox(height: 1800),
                ),
              ],
            ),
          ),
        ),
      );
    }

    Color ink() => t
        .widget<ColoredBox>(
          find.descendant(
            of: find.byKey(page),
            matching: find.byType(ColoredBox),
          ),
        )
        .color;
    await render(0x0b526cff);
    final blue = ink();
    expect(blue.b, greaterThan(blue.r));
    expect(blue.computeLuminance(), lessThan(.04));
    scroll.jumpTo(300);
    await t.pump();
    expect(t.getTopLeft(find.byKey(wash)).dy, inExclusiveRange(-300, -200));
    expect(ink(), blue);
    await render(0xbb2010ff, reduced: true);
    expect(ink().r, greaterThan(ink().b));
    expect(t.getTopLeft(find.byKey(wash)).dy, -300);
    scroll.jumpTo(0);
    await t.pump();
    expect(t.getTopLeft(find.byKey(wash)).dy, 0);
    expect(t.binding.hasScheduledFrame, isFalse);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('Only active visible listening paints a moving backdrop', (
    t,
  ) async {
    final colors = sample([0x0b526cff, 0xffac22ff]);
    Future<void> render({
      bool playing = true,
      bool immersive = true,
      bool reduced = false,
      bool contrast = false,
      bool visible = true,
      bool solid = false,
    }) async {
      await t.pumpWidget(
        MediaQuery(
          data: MediaQueryData(
            disableAnimations: reduced,
            highContrast: contrast,
          ),
          child: AccessScope(
            solid: solid,
            boldRing: false,
            platformMotion: false,
            child: TickerMode(
              enabled: visible,
              child: CoverWash(
                colors: colors,
                playing: playing,
                immersive: immersive,
                dim: .09,
                child: const ColoredBox(color: Colors.black),
              ),
            ),
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 40));
      expect(
        t.binding.hasScheduledFrame,
        playing && immersive && !reduced && !contrast && visible && !solid,
      );
    }

    await render(playing: false);
    await render();
    await render(visible: false);
    await render();
    await render(reduced: true);
    await render(contrast: true);
    await render(solid: true);
    await render(immersive: false);
    await render();
    await render(playing: false);
    await t.pumpWidget(const SizedBox.shrink());
  });
}
