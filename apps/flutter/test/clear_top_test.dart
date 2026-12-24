import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/top_veil.dart';
import 'package:wordperch_playground/ui/clear_top.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';
import 'package:wordperch_playground/ui/ground.dart';
import 'package:wordperch_playground/ui/ground_sheet.dart';
import 'package:wordperch_playground/ui/tones.dart';

const _page = Color(0xff161618), _light = Color(0xfff0f0f0), _clock = 62.0;

void main() {
  final canBlur = ClearTop.canBlur;
  setUp(() => ClearTop.canBlur = true);
  tearDown(() => ClearTop.canBlur = canBlur);

  Future<List<double>> seen(
    WidgetTester tester, {
    required double scrolled,
    bool bar = true,
    bool paper = false,
    bool system = false,
    Color content = const Color(0xffffffff),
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
          child: ToneScope(
            paper ? Tones.paper : Tones.phoneDark,
            child: GroundSheet(
              child: ToneGround(
                paper ? _light : _page,
                child: TopBarShown(
                  AlwaysStoppedAnimation(bar ? 1 : 0),
                  child: SystemBlur(
                    system,
                    child: Builder(
                      builder: (context) => ClearTop(
                        clock: ClearTop.status(context),
                        child: ListView(
                          controller: scroll,
                          padding: EdgeInsets.zero,
                          children: [
                            Grounded(
                              PlainGround.of(content),
                              child: SizedBox(
                                height: 3000,
                                child: ColoredBox(color: content),
                              ),
                            ),
                          ],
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
    scroll.jumpTo(scrolled);
    for (var i = 0; i < 20; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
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
        pixels!.getUint8((y * 402 + 200) * 4).toDouble(),
    ];
  }

  testWidgets('a page at rest is whole up to the top edge', (tester) async {
    expect(await seen(tester, scrolled: 0), everyElement(closeTo(255, 1)));
  });

  testWidgets('content fades behind the clock by the one rule', (tester) async {
    for (final (paper, tone, page) in [
      (false, TopVeil.night, _page),
      (true, TopVeil.day, _light),
    ]) {
      for (final grey in [0, 128, 255]) {
        final shown = await seen(
          tester,
          scrolled: 300,
          paper: paper,
          content: Color.fromARGB(255, grey, grey, grey),
        );
        for (final y in [4, 62, 94, 104, 112, 120, 130, 140, 148, 155]) {
          expect(
            shown[y],
            closeTo(
              tone.over(
                grey.toDouble(),
                page: 255 * page.r,
                share: TopVeil.share(y - _clock),
              ),
              4,
            ),
            reason: '$grey, ${paper ? 'light' : 'dark'}, $y points down',
          );
        }
      }
    }
  });

  testWidgets('the fade has no edge that could read as a band', (tester) async {
    final shown = await seen(tester, scrolled: 300);
    const over = 8, photosOnIos27 = 2.9, rounding = 1;
    final steps = [for (var y = over; y < 874; y++) shown[y] - shown[y - over]];
    expect(
      steps,
      everyElement(
        inInclusiveRange(-rounding, over * photosOnIos27 + rounding),
      ),
    );
  });

  testWidgets('a page whose bar is hidden is whole', (tester) async {
    expect(
      await seen(tester, scrolled: 300, bar: false),
      everyElement(closeTo(255, 1)),
    );
  });

  testWidgets('a page iOS blurs keeps its fade and loses the blur', (
    tester,
  ) async {
    final alone = await seen(tester, scrolled: 300);
    expect(await seen(tester, scrolled: 300, system: true), alone);
    expect(tester.layers.whereType<BackdropShaderLayer>(), isEmpty);
  });

  testWidgets('content starts below the blur iOS draws, and only there', (
    tester,
  ) async {
    addTearDown(tester.view.reset);
    for (final (clock, blurred, top) in [
      (_clock, true, _clock + SystemBlur.reach),
      (_clock, false, _clock),
      (0.0, true, 0.0),
    ]) {
      tester.view
        ..physicalSize = const Size(402, 874)
        ..devicePixelRatio = 1
        ..padding = FakeViewPadding(top: clock)
        ..viewPadding = FakeViewPadding(top: clock);
      late MediaQueryData found;
      late double status;
      await tester.pumpWidget(
        MaterialApp(
          home: SystemBlur(
            blurred,
            child: BelowSystemBlur(
              child: Builder(
                builder: (context) {
                  found = MediaQuery.of(context);
                  status = ClearTop.status(context);
                  return const SizedBox();
                },
              ),
            ),
          ),
        ),
      );
      expect(
        [found.padding.top, found.viewPadding.top, status],
        [top, top, top],
      );
    }
  });

  testWidgets('a fade without any blur hides the page behind the clock', (
    tester,
  ) async {
    Future<double> left(
      int grey, {
      required bool paper,
      required bool blur,
      bool system = false,
    }) async {
      ClearTop.canBlur = blur;
      final rows = await seen(
        tester,
        scrolled: 300,
        paper: paper,
        system: system,
        content: Color.fromARGB(255, grey, grey, grey),
      );
      final page = ((paper ? _light : _page).r * 255).roundToDouble();
      return (rows[40] - page).abs() / (grey - page).abs();
    }

    for (final (paper, grey) in [(true, 0), (true, 60), (false, 255)]) {
      expect(await left(grey, paper: paper, blur: false), lessThan(.08));
      expect(await left(grey, paper: paper, blur: true), greaterThan(.08));
      expect(
        await left(grey, paper: paper, blur: false, system: true),
        greaterThan(.08),
      );
    }
  });
}
