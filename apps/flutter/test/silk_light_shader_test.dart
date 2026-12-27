import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

const _wide = 201, _tall = 332;

Future<int> _steepest(ui.FragmentShader light, double drift) async {
  final values = [
    _wide.toDouble(),
    _tall.toDouble(),
    drift,
    1.0,
    for (final color in const [
      Color(0xff4f7fb8),
      Color(0xff4d8f86),
      Color(0xff161618),
    ]) ...[color.r, color.g, color.b],
    1.0,
  ];
  for (final (i, value) in values.indexed) {
    light.setFloat(i, value);
  }
  final recorder = ui.PictureRecorder();
  Canvas(recorder).drawRect(
    Offset.zero & Size(_wide.toDouble(), _tall.toDouble()),
    Paint()..shader = light,
  );
  final picture = recorder.endRecording();
  final image = await picture.toImage(_wide, _tall);
  final pixels = (await image.toByteData())!;
  image.dispose();
  picture.dispose();
  int at(int x, int y) => pixels.getUint8((y * _wide + x) * 4 + 2);
  var steepest = 0;
  for (var y = 1; y < _tall; y++) {
    for (var x = 1; x < _wide; x++) {
      final here = at(x, y);
      steepest = math.max(steepest, (here - at(x - 1, y)).abs());
      steepest = math.max(steepest, (here - at(x, y - 1)).abs());
    }
  }
  return steepest;
}

void main() {
  testWidgets('the moving light has no edges at any moment', (tester) async {
    await tester.runAsync(() async {
      final program = await ui.FragmentProgram.fromAsset('shaders/silk.frag');
      final light = program.fragmentShader();
      addTearDown(light.dispose);
      for (var i = 0; i < 60; i++) {
        final drift = 21 + i * 1.7;
        expect(await _steepest(light, drift), lessThan(14), reason: '$drift');
      }
    });
  });

  test('no shader takes its random numbers from a sine', () {
    for (final file in Directory('shaders').listSync().whereType<File>()) {
      expect(
        file.readAsStringSync(),
        isNot(contains(RegExp(r'fract\s*\(\s*sin\s*\('))),
        reason: '${file.path} would draw blocks on some graphics chips',
      );
    }
  });
}
