import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/tv/pages.dart';
import 'package:wordperch_playground/ui/cover_light.dart';
import 'package:wordperch_playground/ui/light_ceiling.dart';
import 'package:wordperch_playground/ui/tones.dart';

const screen = Size(1920, 1080);

typedef Painted = void Function(Canvas canvas, Rect cover);

Future<MemoryImage> cover(Painted paint) async {
  final recorder = ui.PictureRecorder();
  const rect = Rect.fromLTWH(0, 0, 120, 170);
  paint(Canvas(recorder), rect);
  final image = await recorder.endRecording().toImage(120, 170);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  return MemoryImage(bytes!.buffer.asUint8List());
}

final covers = <String, Painted>{
  'white': (canvas, rect) => canvas.drawRect(rect, Paint()..color = white),
  'yellow': (canvas, rect) =>
      canvas.drawRect(rect, Paint()..color = const Color(0xffffe600)),
  'black with gold patches': (canvas, rect) {
    canvas.drawRect(rect, Paint()..color = Colors.black);
    for (final at in const [Offset(30, 40), Offset(90, 40), Offset(60, 130)]) {
      canvas.drawCircle(at, 26, Paint()..color = const Color(0xffffc93d));
    }
  },
  'black over white': (canvas, rect) {
    canvas.drawRect(rect, Paint()..color = white);
    canvas.drawRect(
      Rect.fromLTWH(0, 0, rect.width, 85),
      Paint()..color = Colors.black,
    );
  },
  'dark blue': (canvas, rect) =>
      canvas.drawRect(rect, Paint()..color = const Color(0xff0b1a33)),
};

void main() {
  Future<List<Color>> light(
    WidgetTester tester,
    Painted paint, {
    double? ceiling = TvPages.lightBehindWords,
  }) async {
    final image = (await tester.runAsync(() => cover(paint)))!;
    await tester.pumpWidget(const SizedBox());
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: CoverLight.fromImage(
          image,
          screen,
          .25,
          immersive: true,
          ceiling: ceiling,
        ),
      ),
    );
    ui.Image? drawn;
    for (var i = 0; i < 100 && drawn == null; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 20)),
      );
      await tester.pump();
      drawn = tester.widget<RawImage>(find.byType(RawImage)).image;
    }
    final pixels = (await tester.runAsync(() => drawn!.toByteData()))!;
    return [
      for (var y = 0; y < 1080; y += 12)
        for (var x = 0; x < 1920; x += 12)
          Color(
            0xff000000 |
                pixels.getUint8((y * 1920 + x) * 4) << 16 |
                pixels.getUint8((y * 1920 + x) * 4 + 1) << 8 |
                pixels.getUint8((y * 1920 + x) * 4 + 2),
          ),
    ];
  }

  double least(List<Color> grounds, Color ink) => grounds
      .map((ground) => contrast(Color.alphaBlend(ink, ground), ground))
      .reduce(math.min);

  for (final MapEntry(key: name, value: paint) in covers.entries) {
    testWidgets('words stay readable over the light of a $name cover', (
      tester,
    ) async {
      final grounds = await light(tester, paint);
      expect(least(grounds, gold), greaterThan(4.5));
      expect(least(grounds, muted), greaterThan(4.5));
      expect(least(grounds, white.withValues(alpha: .64)), greaterThan(4.5));
    });
  }

  testWidgets('a white cover was too bright before', (tester) async {
    final grounds = await light(tester, covers['white']!, ceiling: null);
    expect(least(grounds, gold), lessThan(4.5));
  });

  testWidgets('a cover still colours the page', (tester) async {
    final grounds = await light(tester, covers['yellow']!);
    final brightest = grounds.reduce(
      (a, b) => a.computeLuminance() > b.computeLuminance() ? a : b,
    );
    expect(brightest.r, greaterThan(brightest.b + .08));
  });
}
