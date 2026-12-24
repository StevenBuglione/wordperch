import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/experiments/web_glass/page.dart';
import 'package:wordperch_playground/ui/backdrop_strip.dart';
import 'package:wordperch_playground/ui/clear_top.dart';

void main() {
  testWidgets('the top fade looks the same drawn through a strip', (
    tester,
  ) async {
    tester.view
      ..physicalSize = const Size(1206, 2622)
      ..devicePixelRatio = 3
      ..padding = const FakeViewPadding(top: 186);
    addTearDown(tester.view.reset);
    addTearDown(() => StripLayer.used = false);
    final covers = (await tester.runAsync(() => paintCovers(6)))!;

    Future<List<int>> shot({required bool strip}) async {
      StripLayer.used = strip;
      final key = GlobalKey(), scroll = ScrollController();
      await tester.pumpWidget(
        RepaintBoundary(
          key: key,
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: MediaQuery.fromView(
              view: tester.view,
              child: ClearTop(
                key: UniqueKey(),
                clock: 62,
                child: ListView(
                  controller: scroll,
                  children: [
                    for (final cover in covers) RawImage(image: cover),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
      scroll.jumpTo(300);
      for (var i = 0; i < 4; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 60)),
        );
        await tester.pump(const Duration(milliseconds: 400));
      }
      return (await tester.runAsync(() async {
        final box =
            key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
        final data = await (await box.toImage(pixelRatio: 3)).toByteData();
        return data!.buffer.asUint8List();
      }))!;
    }

    final whileLoading = await shot(strip: false);
    final direct = await shot(strip: false);
    expect(whileLoading, direct);
    final again = await shot(strip: false);
    expect(again, direct);
    StripLayer.taken = 0;
    final strip = await shot(strip: true);
    expect(StripLayer.taken, greaterThan(0));
    var most = 0;
    for (var i = 0; i < direct.length; i++) {
      most = math.max(most, (direct[i] - strip[i]).abs());
    }
    expect(most, lessThan(4));
  }, skip: !ui.ImageFilter.isShaderFilterSupported);
}
