import 'dart:ui' as ui;

import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/small_picture.dart';

void main() {
  test('each cell is the average of its own block', () {
    const width = 2, height = 3, grain = 4;
    final rgba = [
      for (var y = 0; y < height * grain; y++)
        for (var x = 0; x < width * grain; x++) ...[
          x ~/ grain * 100 + (x.isEven ? 0 : 20),
          y ~/ grain * 50 + (y.isEven ? 0 : 10),
          0,
          255,
        ],
    ];
    final found = averaged(rgba, width, height, grain);
    for (var y = 0; y < height; y++) {
      for (var x = 0; x < width; x++) {
        final at = (y * width + x) * 4;
        expect(
          [for (var i = 0; i < 4; i++) found.getUint8(at + i)],
          [x * 100 + 10, y * 50 + 5, 0, 255],
        );
      }
    }
  });

  testWidgets(
    'a picture keeps its colours and stays the right way up',
    (tester) => tester.runAsync(() async {
      const top = Color(0xffc02020), bottom = Color(0xff2020c0);
      final recorder = ui.PictureRecorder();
      Canvas(recorder)
        ..drawRect(const Rect.fromLTWH(0, 0, 60, 45), Paint()..color = top)
        ..drawRect(const Rect.fromLTWH(0, 45, 60, 45), Paint()..color = bottom);
      final picture = await recorder.endRecording().toImage(60, 90);
      addTearDown(picture.dispose);
      final found = (await smallPicture(Object(), picture, 6, 9))!;
      expect(found.lengthInBytes, 6 * 9 * 4);
      expect(
        [for (var i = 0; i < 4; i++) found.getUint8(i)],
        [192, 32, 32, 255],
      );
      expect(
        [for (var i = 0; i < 4; i++) found.getUint8(53 * 4 + i)],
        [32, 32, 192, 255],
      );
    }),
  );
}
