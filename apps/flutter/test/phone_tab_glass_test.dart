import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/phone_glass.dart';
import 'package:wordperch_playground/ui/phone_tab_glass.dart';
import 'package:wordperch_playground/ui/phone_tab_ink.dart';
import 'package:wordperch_playground/ui/tab_refraction.dart';

Future<ByteData> _pixels(WidgetTester t, GlobalKey key) async {
  final surface =
      key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
  return (await t.runAsync(() async {
    final raster = await surface.toImage();
    try {
      return await raster.toByteData();
    } finally {
      raster.dispose();
    }
  }))!;
}

Future<ByteData> _strokes(
  WidgetTester t,
  double shift, [
  ui.FragmentProgram? program,
]) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(402, 874);
  addTearDown(t.view.reset);
  final key = GlobalKey();
  const glass = Size(98, 70);

  await t.pumpWidget(
    RepaintBoundary(
      key: key,
      child: MediaQuery(
        data: const MediaQueryData(size: Size(402, 874)),
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: ColoredBox(
            color: Colors.black,
            child: Stack(
              children: [
                Positioned(
                  left: 166,
                  top: 782,
                  width: 70,
                  height: 54,
                  child: PhoneTabInk(
                    program: program,
                    glass: glass,
                    shift: shift,
                    lift: 1,
                    child: Stack(
                      children: [
                        for (final dx in [-19.0, 0.0, 19.0])
                          Positioned(
                            left: 35 + dx - 1,
                            top: 0,
                            width: 3,
                            height: 54,
                            child: const ColoredBox(color: Colors.white),
                          ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );
  return _pixels(t, key);
}

void main() {
  testWidgets(
    'A raised tab splits color at the rim and keeps the inner strokes neutral',
    (t) async {
      final program = await t.runAsync(() => TabRefraction.ready);
      expect(program, isNotNull);
      for (final shift in [-24.0, 0.0, 24.0]) {
        final pixels = await _strokes(t, shift, program);
        int channel(int dx, int channel) =>
            pixels.getUint8((809 * 402 + 201 + dx) * 4 + channel);
        int split(int dx) => channel(dx, 1) - channel(dx, 2);
        expect(channel(0, 1), 255);
        expect(split(0), 0);
        for (final side in [-1, 1]) {
          final colors = [for (var x = 16; x <= 26; x++) split(x * side)];
          if (side * shift < 0) {
            expect(colors, contains(greaterThan(42)));
            expect(colors, contains(lessThan(-42)));
          } else {
            expect(colors, everyElement(0));
          }
        }
      }
    },
  );

  testWidgets('Dock dims bright covers but keeps fine detail in the backdrop', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
    final key = GlobalKey();
    await t.pumpWidget(
      RepaintBoundary(
        key: key,
        child: MediaQuery(
          data: const MediaQueryData(size: Size(402, 874)),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: ColoredBox(
              color: Colors.white,
              child: Stack(
                children: [
                  for (var x = 136.0; x < 236; x += 4)
                    Positioned(
                      left: x,
                      top: 740,
                      width: 2,
                      height: 125,
                      child: const ColoredBox(color: Colors.black),
                    ),
                  const Positioned(
                    left: 250,
                    top: 740,
                    width: 50,
                    height: 125,
                    child: ColoredBox(color: Colors.black),
                  ),
                  const Positioned(
                    left: 20,
                    top: 778,
                    width: 362,
                    height: 62,
                    child: PhoneGlass(
                      radius: 50,
                      overArtwork: true,
                      dock: true,
                      child: SizedBox.expand(),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    final pixels = await _pixels(t, key);
    int red(int x) => pixels.getUint8((809 * 402 + x) * 4);
    expect(red(90), lessThan(119));
    expect(red(275), inExclusiveRange(0, red(90) - 40));
    expect(red(183) - red(181), greaterThan(12));
  });

  testWidgets('The raised rim samples the artwork beyond both long edges', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
    final key = GlobalKey();
    const size = Size(98, 66);
    for (final lift in [0.0, 1.0]) {
      await t.pumpWidget(
        RepaintBoundary(
          key: key,
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: ColoredBox(
              color: Colors.black,
              child: Stack(
                children: [
                  for (final top in [752.0, 844.0])
                    Positioned(
                      left: 120,
                      width: 160,
                      height: 22,
                      top: top,
                      child: ColoredBox(
                        color: top < 800
                            ? const Color(0xffff0000)
                            : const Color(0xff0000ff),
                      ),
                    ),
                  Positioned(
                    left: 152,
                    top: 776,
                    width: size.width,
                    height: size.height,
                    child: PhoneTabGlass(size: size, lift: lift),
                  ),
                ],
              ),
            ),
          ),
        ),
      );
      final pixels = await _pixels(t, key);
      int tint(int y) {
        final offset = (402 * y + 201) * 4;
        return pixels.getUint8(offset) - pixels.getUint8(offset + 2);
      }

      expect(tint(809).abs(), lessThan(10));
      expect(tint(779), lift == 0 ? lessThan(10) : greaterThan(60));
      expect(tint(838), lift == 0 ? greaterThan(-10) : lessThan(-60));
    }
  });

  testWidgets('A raised tab magnifies only the artwork inside its own bounds', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
    final key = GlobalKey();
    const size = Size(98, 70);
    for (final x in [63, 201, 339]) {
      for (final lift in [0.0, 1.0]) {
        await t.pumpWidget(
          RepaintBoundary(
            key: key,
            child: Directionality(
              textDirection: TextDirection.ltr,
              child: ColoredBox(
                color: Colors.black,
                child: Stack(
                  children: [
                    for (final delta in [-22, 22])
                      Positioned(
                        left: x + delta - 2,
                        top: 740,
                        width: 4,
                        height: 125,
                        child: const ColoredBox(color: Colors.white),
                      ),
                    Positioned.fromRect(
                      rect: Rect.fromCenter(
                        center: Offset(x.toDouble(), 809),
                        width: size.width,
                        height: size.height,
                      ),
                      child: PhoneTabGlass(size: size, lift: lift),
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
        final pixels = await _pixels(t, key);
        int red(int dx, int y) => pixels.getUint8((y * 402 + x + dx) * 4);
        for (final side in [-1, 1]) {
          expect(red(side * 22, 765), 255);
          expect(red(side * 28, 765), 0);
          expect(
            red(side * 22, 809),
            lift == 0 ? greaterThan(90) : lessThan(70),
          );
          expect(
            red(side * 28, 809),
            lift == 0 ? lessThan(70) : greaterThan(150),
          );
        }
      }
    }
  });

  testWidgets(
    'A moving tab bends ink continuously at either edge and leaves the center sharp',
    (t) async {
      for (final shift in [-24.0, 0.0, 24.0]) {
        final bytes = await _strokes(t, shift);
        int red(int dx, [int dy = 0]) =>
            bytes.getUint8(((809 + dy) * 402 + 201 + dx) * 4);
        expect(red(0), 255);
        expect(red(0, -30), 0);
        for (final side in [-1, 1]) {
          final bent = side * shift < 0;
          expect(red(side * 18), bent ? 0 : 255);
          for (var dx = 19; dx <= 22; dx++) {
            expect(
              red(side * dx),
              bent || dx <= 20 ? greaterThan(120) : 0,
              reason: 'The stroke should stay continuous on side $side at $dx',
            );
          }
          expect(red(side * 25), 0);
        }
      }
    },
  );
  testWidgets(
    'A traveling tab reuses the ink and refreshes it when the label changes',
    (t) async {
      final paints = <Color>[];
      Widget tab(double shift, Color color) => MediaQuery(
        data: const MediaQueryData(size: Size(402, 874), devicePixelRatio: 3),
        child: Center(
          child: SizedBox(
            width: 70,
            height: 54,
            child: PhoneTabInk(
              glass: const Size(98, 70),
              shift: shift,
              lift: 1,
              child: CustomPaint(painter: _CountInk(paints, color)),
            ),
          ),
        ),
      );
      for (final dx in [12.0, 21.0, 37.0, 18.0]) {
        await t.pumpWidget(tab(dx, Colors.blue));
      }
      expect(paints, [Colors.blue]);
      await t.pumpWidget(tab(20, Colors.cyan));
      expect(paints, [Colors.blue, Colors.cyan]);
      await t.pumpWidget(const SizedBox.shrink());
      expect(t.takeException(), isNull);
    },
  );
}

class _CountInk extends CustomPainter {
  const _CountInk(this.paints, this.color);
  final List<Color> paints;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    paints.add(color);
    canvas.drawRect(Offset.zero & size, Paint()..color = color);
  }

  @override
  bool shouldRepaint(_CountInk old) => color != old.color;
}
