import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/couch/glow.dart';
import 'package:wordperch_playground/ui/couch/glow_picture.dart';
import 'package:wordperch_playground/ui/cover_colors.dart';
import 'package:wordperch_playground/ui/soft_fall.dart';

void main() {
  test('a fall passes its stops and never turns a corner', () {
    const stops = [0.0, .42, .7], alphas = [.8, .44, 0.0];
    double at(double place) => SoftFall.at(stops, alphas, place);
    for (final (i, stop) in stops.indexed) {
      expect(at(stop), closeTo(alphas[i], 1e-9));
    }
    const step = .005;
    for (var place = step; place < 1 - step; place += step) {
      final before = at(place) - at(place - step);
      final after = at(place + step) - at(place);
      expect(after, lessThanOrEqualTo(1e-9));
      expect((after - before).abs(), lessThan(.0012), reason: '$place');
    }
  });

  testWidgets('a gold cover keeps its pale sky without a tint', (tester) async {
    await tester.runAsync(() async {
      final recorder = ui.PictureRecorder();
      Canvas(recorder)
        ..drawRect(
          const Rect.fromLTWH(0, 0, 120, 110),
          Paint()..color = const Color(0xffe6e6e6),
        )
        ..drawRect(
          const Rect.fromLTWH(0, 110, 120, 70),
          Paint()..color = const Color(0xffc8a018),
        );
      final cover = await recorder.endRecording().toImage(120, 180);
      final colors = (await CoverColors.resolve(Object(), cover))!;
      expect(colors.primary.hue, inInclusiveRange(40, 72));
      expect(colors.primary.saturation, greaterThan(.4));
      final picture = await GlowPicture.draw(GlowSource(colors, cover));
      final data = (await picture.toByteData())!;
      final spot = (40 * picture.width + picture.width - 40) * 4;
      final (red, green, blue) = (
        data.getUint8(spot),
        data.getUint8(spot + 1),
        data.getUint8(spot + 2),
      );
      expect(red, greaterThan(80));
      expect(green, greaterThan((red + blue) / 2 - 4));
    });
  });
}
