import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/clear_top.dart';
import 'package:wordperch_playground/ui/ground_sheet.dart';
import 'package:wordperch_playground/ui/tones.dart';

void main() {
  testWidgets('a still page gets its blur once the shader has loaded', (
    tester,
  ) async {
    tester.view
      ..physicalSize = const Size(402, 874)
      ..devicePixelRatio = 1
      ..padding = const FakeViewPadding(top: 62);
    addTearDown(tester.view.reset);

    Future<List<int>> shot() async {
      final scroll = ScrollController(), sheet = GlobalKey();
      addTearDown(scroll.dispose);
      await tester.pumpWidget(
        MaterialApp(
          key: UniqueKey(),
          home: RepaintBoundary(
            key: sheet,
            child: ToneScope(
              Tones.phoneDark,
              child: GroundSheet(
                child: ColoredBox(
                  color: const Color(0xff161618),
                  child: TopBarShown(
                    kAlwaysCompleteAnimation,
                    child: ClearTop(
                      clock: 62,
                      child: ListView.builder(
                        controller: scroll,
                        padding: EdgeInsets.zero,
                        itemExtent: 6,
                        itemBuilder: (_, row) => ColoredBox(
                          color: Color(row.isEven ? 0xffffffff : 0xff000000),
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
      for (var i = 0; i < 20; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 5)),
        );
        await tester.pump(const Duration(milliseconds: 16));
      }
      final page =
          sheet.currentContext!.findRenderObject()! as RenderRepaintBoundary;
      return (await tester.runAsync(() async {
        final image = await page.toImage();
        final data = await image.toByteData();
        image.dispose();
        return data!.buffer.asUint8List();
      }))!;
    }

    final whileLoading = await shot();
    expect(whileLoading, await shot());
  }, skip: !ui.ImageFilter.isShaderFilterSupported);
}
