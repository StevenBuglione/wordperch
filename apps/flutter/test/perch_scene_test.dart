import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/perch/openings.dart';
import 'package:wordperch_playground/reader/perch/palette.dart';
import 'package:wordperch_playground/reader/perch/scene.dart';
import 'package:wordperch_playground/reader/perch/shapes.dart';
import 'package:wordperch_playground/reader/perch/stage.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<Uint8List> picture(Stage stage, PerchMoment moment) async {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder)
      ..drawColor(stage.palette.ground, BlendMode.src);
    stage.paintMoment(canvas, moment);
    final image = await recorder.endRecording().toImage(393, 852);
    final bytes = await image.toByteData();
    image.dispose();
    return bytes!.buffer.asUint8List();
  }

  test('there are nine openings and each has its own name', () {
    expect(openings, hasLength(9));
    expect(openingIds.toSet(), hasLength(9));
    expect(openingIds.first, 'words');
    expect(openingNamed('no such opening').id, 'words');
  });

  for (final dark in [true, false]) {
    final mode = dark ? 'dark' : 'light';
    testWidgets('every opening ends on the same page in $mode', (tester) async {
      await tester.runAsync(() async {
        final stage = Stage(PerchPalette.of(dark: dark));
        for (final t in [openingEnd, 5.31, 9.05, 40.0]) {
          final expected = await picture(
            stage,
            PerchMoment(opening: openings.first, clock: t),
          );
          for (final opening in openings.skip(1)) {
            expect(
              await picture(stage, PerchMoment(opening: opening, clock: t)),
              orderedEquals(expected),
              reason: '${opening.id} at $t',
            );
          }
        }
        stage.dispose();
      });
    });

    testWidgets('no opening jumps as it finishes in $mode', (tester) async {
      await tester.runAsync(() async {
        final stage = Stage(PerchPalette.of(dark: dark));
        for (final opening in openings) {
          final before = await picture(
            stage,
            PerchMoment(opening: opening, clock: openingEnd - .001),
          );
          final after = await picture(
            stage,
            PerchMoment(opening: opening, clock: openingEnd),
          );
          var worst = 0;
          for (var i = 0; i < before.length; i++) {
            final change = (before[i] - after[i]).abs();
            if (change > worst) worst = change;
          }
          expect(worst, lessThan(24), reason: opening.id);
        }
        stage.dispose();
      });
    });

    testWidgets('every opening plays without a fault in $mode', (tester) async {
      await tester.runAsync(() async {
        final stage = Stage(PerchPalette.of(dark: dark));
        for (final opening in openings) {
          final middle = <Uint8List>[];
          for (var t = 0.0; t < 3.6; t += .1) {
            final frame = await picture(
              stage,
              PerchMoment(opening: opening, clock: t),
            );
            if ((t - 1.5).abs() < .01) middle.add(frame);
          }
          final rest = await picture(
            stage,
            PerchMoment(opening: opening, clock: openingEnd),
          );
          expect(middle.single, isNot(orderedEquals(rest)));
        }
        stage.dispose();
      });
    });
  }
}
