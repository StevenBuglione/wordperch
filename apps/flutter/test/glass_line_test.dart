import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_look.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

void main() {
  testWidgets('drawn glass on white has the thin line of iOS 27.2', (
    tester,
  ) async {
    tester.view
      ..physicalSize = const Size(300, 300)
      ..devicePixelRatio = 3;
    addTearDown(tester.view.reset);
    final key = GlobalKey();
    await tester.pumpWidget(
      RepaintBoundary(
        key: key,
        child: ColoredBox(
          color: Colors.white,
          child: Center(
            child: SizedBox.square(
              dimension: 44,
              child: GlassPane(
                look: GlassLook.day,
                shapes: (s) => [GlassShape(Offset.zero & s, 22)],
                child: const SizedBox.expand(),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.runAsync(() async {
      final i =
          await (key.currentContext!.findRenderObject()!
                  as RenderRepaintBoundary)
              .toImage(pixelRatio: 3);
      final data = (await i.toByteData())!;
      double dark(Iterable<int> places) =>
          places.fold(0, (sum, at) => sum + 254 - data.getUint8(at * 4));
      expect(
        dark([for (var x = 80; x < 88; x++) 150 * 300 + x]),
        closeTo(97, 12),
      );
      expect(
        dark([for (var y = 80; y < 88; y++) y * 300 + 150]),
        closeTo(37, 12),
      );
    });
  });
}
