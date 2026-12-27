@Tags(['impeller'])
library;

import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/glass_tone.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';
import 'package:wordperch_playground/ui/glass_look.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

const _screen = Size(240, 120);
const _keep = String.fromEnvironment('KEEP');

void main() {
  Future<List<int>> shot(
    WidgetTester tester,
    GlassLook look, {
    required Color page,
    Color? ink,
  }) async {
    tester.view
      ..devicePixelRatio = 3
      ..physicalSize = _screen * 3;
    addTearDown(tester.view.reset);
    final sheet = GlobalKey();
    await tester.runAsync(GlassBend.ready.makeReady);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: RepaintBoundary(
          key: sheet,
          child: Stack(
            fit: StackFit.expand,
            children: [
              ColoredBox(color: page),
              if (ink != null)
                for (var stroke = 0; stroke < 5; stroke++)
                  Positioned(
                    left: 61 + 25.2 * stroke,
                    top: 50,
                    width: 3.5,
                    height: 20,
                    child: ColoredBox(color: ink),
                  ),
              Center(
                child: SizedBox(
                  width: 200,
                  height: 62,
                  child: GlassPane(
                    look: look,
                    shapes: (size) => [GlassShape(Offset.zero & size, 31)],
                    child: const SizedBox.expand(),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
    await tester.pump(const Duration(milliseconds: 16));
    final seen =
        sheet.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    return (await tester.runAsync(() async {
      final image = await seen.toImage(pixelRatio: 3);
      final data = await image.toByteData();
      image.dispose();
      return data!.buffer.asUint8List();
    }))!;
  }

  List<double> middle(List<int> pixels) {
    final wide = (_screen.width * 3).round();
    final row = (_screen.height * 1.5).round() * wide * 4;
    return [
      for (var x = 58 * 3; x < 182 * 3; x++)
        greyOf(
          pixels[row + x * 4].toDouble(),
          pixels[row + x * 4 + 1].toDouble(),
          pixels[row + x * 4 + 2].toDouble(),
        ),
    ];
  }

  for (final (name, look, page, ink) in [
    ('dark', GlassLook.night, const Color(0xff151517), Colors.white),
    ('light', GlassLook.day, const Color(0xfff3f0e9), const Color(0xff1b1b18)),
  ]) {
    testWidgets('letters behind $name glass have no outline of their own', (
      tester,
    ) async {
      final letters = await shot(tester, look, page: page, ink: ink);
      final flat = await shot(tester, look, page: page);
      if (_keep.isNotEmpty) {
        File('$_keep-$name-letters.rgba').writeAsBytesSync(letters);
        File('$_keep-$name-flat.rgba').writeAsBytesSync(flat);
      }
      final row = middle(letters), ground = middle(flat).first;
      double apart(int at) => (row[at] - ground).abs();
      final strokes = [
        for (var stroke = 0; stroke < 5; stroke++)
          apart(((61 + 25.2 * stroke + 1.75 - 58) * 3).round()),
      ];
      final most = [for (var at = 0; at < row.length; at++) apart(at)];
      expect(strokes.reduce(math.min), greaterThan(3));
      expect(most.reduce(math.max), lessThan(strokes.reduce(math.max) + 6));
    });
  }
}
