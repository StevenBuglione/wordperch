import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';
import 'package:wordperch_playground/ui/glass_look.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

void main() {
  test('a shape takes its tone from its size unless it says otherwise', () {
    const small = Rect.fromLTWH(0, 0, 44, 44);
    const large = Rect.fromLTWH(0, 0, 200, 200);
    expect(const GlassShape(small, 22).largeness, 0);
    expect(const GlassShape(large, 30).largeness, 1);
    expect(const GlassShape(small, 22, body: .4).largeness, .4);
    expect(const GlassShape(large, 30, body: 0).largeness, 0);
  });

  testWidgets('the tone a shape asks for reaches the glass that is drawn', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(402, 874));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    Future<String> drawn(double side, double? body) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeData(platform: TargetPlatform.iOS),
          home: Center(
            child: SizedBox.square(
              dimension: side,
              child: GlassPane(
                key: UniqueKey(),
                look: GlassLook.night,
                shapes: (size) => [
                  GlassShape(Offset.zero & size, 22, body: body),
                ],
                child: const SizedBox.expand(),
              ),
            ),
          ),
        ),
      );
      final glass = tester.renderObject<RenderGlass>(
        find.byWidgetPredicate((widget) => widget is GlassPane),
      );
      expect(glass.shown.single.body, body);
      return tester.layers
          .whereType<BackdropFilterLayer>()
          .map((layer) => '${layer.filter}')
          .join();
    }

    final small = await drawn(44, null);
    final large = await drawn(200, null);
    expect(small, isNot(large));
    expect(await drawn(44, 1), large);
    expect(await drawn(200, 0), small);
  });

  test(
    'large glass softens the page as Apple does and small glass keeps it sharp',
    () async {
      TestWidgetsFlutterBinding.ensureInitialized();
      final program = await ui.FragmentProgram.fromAsset('shaders/glass.frag');
      const button = GlassShape(Rect.fromLTWH(0, 0, 44, 44), 22);
      const card = GlassShape(Rect.fromLTWH(0, 60, 250, 210), 26);
      List<double> softened(GlassLook look, List<GlassShape> shapes) => [
        for (final (pass, sizes) in BentGlassLayer.passes(look, shapes))
          if (pass == GlassPass.detail)
            (BentGlassLayer(program, pass)
                  ..look = look
                  ..sizes = sizes
                  ..shapes = shapes)
                .softens,
      ];
      for (final look in [GlassLook.night, GlassLook.day]) {
        expect(softened(look, [button]), [0]);
        expect(softened(look, [card]), [5]);
        expect(softened(look, [button, card]), [0, 5]);
        expect(softened(look, [button, button]), [0]);
      }
      expect(BentGlassLayer.passes(GlassLook.nightLens, [button]), [
        (GlassPass.whole, null),
      ]);
    },
  );
}
