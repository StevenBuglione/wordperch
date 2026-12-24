import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/clear_top.dart';

const _page = Color(0xff101418), _clock = 62.0;

void main() {
  Future<List<double>> seen(
    WidgetTester tester, {
    required double scrolled,
    bool bar = true,
  }) async {
    tester.view
      ..physicalSize = const Size(402, 874)
      ..devicePixelRatio = 1
      ..padding = const FakeViewPadding(top: _clock);
    addTearDown(tester.view.reset);
    final scroll = ScrollController(), sheet = GlobalKey();
    addTearDown(scroll.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: RepaintBoundary(
          key: sheet,
          child: ColoredBox(
            color: _page,
            child: TopBarShown(
              AlwaysStoppedAnimation(bar ? 1 : 0),
              child: ClearTop(
                clock: _clock,
                child: ListView(
                  controller: scroll,
                  padding: EdgeInsets.zero,
                  children: [
                    const SizedBox(
                      height: 3000,
                      child: ColoredBox(color: Color(0xffffffff)),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
    scroll.jumpTo(scrolled);
    await tester.pump();
    final picture =
        sheet.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    final pixels = await tester.runAsync(() async {
      final image = await picture.toImage();
      final data = await image.toByteData();
      image.dispose();
      return data!;
    });
    return [
      for (var y = 0; y < 874; y++)
        (pixels!.getUint8((y * 402 + 200) * 4) - 0x10) / (0xff - 0x10),
    ];
  }

  testWidgets('a page at rest is whole up to the top edge', (tester) async {
    expect(await seen(tester, scrolled: 0), everyElement(closeTo(1, .01)));
  });

  testWidgets('content fades behind the clock as it does on an iPhone', (
    tester,
  ) async {
    final left = await seen(tester, scrolled: 300);
    for (final (y, measured) in [
      (4, .14),
      (58, .14),
      (76, .20),
      (100, .48),
      (112, .69),
      (124, .88),
      (136, .97),
      (154, 1.0),
      (600, 1.0),
    ]) {
      expect(left[y], closeTo(measured, .04), reason: '$y points down');
    }
  });

  testWidgets('the fade has no edge that could read as a band', (tester) async {
    final left = await seen(tester, scrolled: 300);
    final steps = [for (var y = 1; y < 874; y++) left[y] - left[y - 1]];
    expect(steps, everyElement(inInclusiveRange(-.005, .025)));
    final bends = [
      for (var y = 5; y < 868; y++)
        ((left[y + 5] - left[y]) - (left[y] - left[y - 5])).abs(),
    ];
    expect(bends, everyElement(lessThan(.04)));
  });

  testWidgets('a page whose bar is hidden is whole', (tester) async {
    expect(
      await seen(tester, scrolled: 300, bar: false),
      everyElement(closeTo(1, .01)),
    );
  });
}
