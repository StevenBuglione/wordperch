import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/couch/soft_shade.dart';

Future<List<int>> _drawn(void Function(Canvas canvas) draw) async {
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder)
    ..drawColor(const Color(0xffffffff), BlendMode.src);
  draw(canvas);
  final picture = recorder.endRecording();
  final image = await picture.toImage(1000, 1200);
  final bytes = await image.toByteData();
  picture.dispose();
  image.dispose();
  return [for (var i = 0; i < bytes!.lengthInBytes; i += 4) bytes.getUint8(i)];
}

void main() {
  testWidgets('the ready-made shadow looks like the one drawn each time', (
    tester,
  ) async {
    debugDisableShadows = false;
    await tester.runAsync(() async {
      ShadePicture.prepare();
      while (ShadePicture.ready.value == null) {
        await Future<void>.delayed(const Duration(milliseconds: 5));
      }
      final ready = ShadePicture.ready.value!;
      for (final size in const [Size(480, 640), Size(426, 640)]) {
        final box = const Offset(260, 200) & size;
        final each = await _drawn(
          (canvas) => canvas.drawRRect(
            RRect.fromRectAndRadius(
              box,
              const Radius.circular(14),
            ).shift(SoftShade.shadow.offset),
            SoftShade.shadow.toPaint(),
          ),
        );
        final once = await _drawn(
          (canvas) => ShadePicture.paint(canvas, ready, box),
        );
        var most = 0, all = 0;
        for (var i = 0; i < each.length; i++) {
          final off = (each[i] - once[i]).abs();
          most = math.max(most, off);
          all += off;
        }
        expect(each.reduce(math.min), lessThan(150));
        expect(most, lessThanOrEqualTo(6), reason: '$size');
        expect(all / each.length, lessThan(1), reason: '$size');
      }
    });
    debugDisableShadows = true;
  });
}
