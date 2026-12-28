import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/orb_light.dart';

const _side = 200;
const OrbPose _calm = (
  drift: 3,
  core: .5,
  rim: .3,
  spin: 1,
  gather: 0,
  life: 1,
);
const OrbTint _gold = (
  first: Color(0xffc2ac61),
  second: Color(0xff40b4b3),
  paper: false,
);

Future<Uint8List> _drawn(
  OrbPose pose,
  OrbTint tint, {
  double size = 100,
}) async {
  final program = await ui.FragmentProgram.fromAsset('shaders/orb.frag');
  final light = OrbLight(program);
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder)..drawColor(const Color(0xff000000), .src);
  light.paint(canvas, const Offset(100, 100), 50, 1, pose, tint, size);
  final picture = recorder.endRecording();
  final image = await picture.toImage(_side, _side);
  final bytes = (await image.toByteData())!;
  image.dispose();
  picture.dispose();
  light.dispose();
  return bytes.buffer.asUint8List();
}

List<double> _mean(Uint8List pixels) => [
  for (var part = 0; part < 3; part++)
    [
          for (var at = part; at < pixels.length; at += 4) pixels[at],
        ].reduce((a, b) => a + b) *
        4 /
        pixels.length,
];

double _apart(Uint8List one, Uint8List other) {
  var sum = 0;
  for (var i = 0; i < one.length; i++) {
    sum += (one[i] - other[i]).abs();
  }
  return sum / one.length;
}

void main() {
  for (final (part, name, color) in const [
    (0, 'red', Color(0xffff0000)),
    (1, 'green', Color(0xff00ff00)),
    (2, 'blue', Color(0xff0000ff)),
  ]) {
    testWidgets('an orb in $name is $name', (tester) async {
      await tester.runAsync(() async {
        const black = Color(0xff000000);
        for (final tint in [
          (first: color, second: black, paper: false),
          (first: black, second: color, paper: false),
        ]) {
          final seen = _mean(await _drawn(_calm, tint));
          for (final other in [0, 1, 2]) {
            if (other == part) continue;
            expect(seen[part], greaterThan(seen[other] + 1), reason: '$seen');
          }
        }
      });
    });
  }

  testWidgets('everything the orb is told changes how it looks', (
    tester,
  ) async {
    await tester.runAsync(() async {
      final before = await _drawn(_calm, _gold);
      final (:drift, :core, :rim, :spin, :gather, :life) = _calm;
      final told = {
        'drift': (
          drift: 9.0,
          core: core,
          rim: rim,
          spin: spin,
          gather: gather,
          life: life,
        ),
        'core': (
          drift: drift,
          core: 1.0,
          rim: rim,
          spin: spin,
          gather: gather,
          life: life,
        ),
        'rim': (
          drift: drift,
          core: core,
          rim: 1.0,
          spin: spin,
          gather: gather,
          life: life,
        ),
        'spin': (
          drift: drift,
          core: core,
          rim: rim,
          spin: 2.5,
          gather: gather,
          life: life,
        ),
        'gather': (
          drift: drift,
          core: core,
          rim: rim,
          spin: spin,
          gather: 1.0,
          life: life,
        ),
        'life': (
          drift: drift,
          core: core,
          rim: rim,
          spin: spin,
          gather: gather,
          life: .2,
        ),
      };
      final changes = {
        for (final MapEntry(:key, :value) in told.entries)
          key: _apart(before, await _drawn(value, _gold)),
        'paper': _apart(
          before,
          await _drawn(_calm, (
            first: _gold.first,
            second: _gold.second,
            paper: true,
          )),
        ),
        'small': _apart(before, await _drawn(_calm, _gold, size: 40)),
      };
      for (final MapEntry(:key, :value) in changes.entries) {
        expect(value, greaterThan(.2), reason: key);
      }
      final brighter = _mean(await _drawn(told['core']!, _gold));
      expect(
        brighter.reduce((a, b) => a + b),
        greaterThan(_mean(before).reduce((a, b) => a + b)),
        reason: 'a stronger core shines more',
      );
    });
  });
}
