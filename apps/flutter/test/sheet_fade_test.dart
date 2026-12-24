@Tags(['impeller'])
library;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/settings/route.dart';
import 'package:wordperch_playground/ui/clear_top.dart';
import 'package:wordperch_playground/ui/ground_sheet.dart';
import 'package:wordperch_playground/ui/tones.dart';

void main() {
  testWidgets('what lies above a sheet never shows in its top', (tester) async {
    tester.view
      ..physicalSize = const Size(402, 874)
      ..devicePixelRatio = 1
      ..padding = const FakeViewPadding(top: 62);
    addTearDown(tester.view.reset);

    Future<List<int>> middleUnder(Color above) async {
      final scroll = ScrollController(), screen = GlobalKey();
      addTearDown(scroll.dispose);
      await tester.pumpWidget(
        MaterialApp(
          key: UniqueKey(),
          home: RepaintBoundary(
            key: screen,
            child: ToneScope(
              Tones.paper,
              child: GroundSheet(
                child: ColoredBox(
                  color: above,
                  child: SafeArea(
                    bottom: false,
                    child: settingsBounds(
                      ColoredBox(
                        color: Tones.paper.canvas,
                        child: ClearTop(
                          clock: 0,
                          child: ListView.builder(
                            controller: scroll,
                            padding: EdgeInsets.zero,
                            itemExtent: 40,
                            itemBuilder: (_, row) => ColoredBox(
                              color: row.isEven ? Colors.white : Colors.white70,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      );
      scroll.jumpTo(300);
      for (var i = 0; i < 40; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 5)),
        );
        await tester.pump(const Duration(milliseconds: 40));
      }
      final page =
          screen.currentContext!.findRenderObject()! as RenderRepaintBoundary;
      return (await tester.runAsync(() async {
        final image = await page.toImage();
        final data = await image.toByteData();
        image.dispose();
        return [
          for (var row = 64; row < 160; row++)
            data!.getUint8((row * 402 + 201) * 4),
        ];
      }))!;
    }

    await middleUnder(Colors.black);
    final dark = await middleUnder(Colors.black);
    final light = await middleUnder(Colors.white);
    expect(dark, light);
    expect(dark.first, greaterThan(225));
  });
}
