import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/backdrop_strip.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';
import 'package:wordperch_playground/ui/glass_look.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

class _Fill extends CustomPainter {
  _Fill(this.color) : super(repaint: color);
  final ValueNotifier<Color> color;

  @override
  void paint(Canvas canvas, Size size) =>
      canvas.drawRect(Offset.zero & size, Paint()..color = color.value);

  @override
  bool shouldRepaint(_Fill old) => old.color != color;
}

void main() {
  const red = Color(0xffff0000), blue = Color(0xff0000ff);
  late ValueNotifier<Color> deep, over;
  late ScrollController scroll;
  final key = GlobalKey();

  Widget pane(double top) => Positioned.fill(
    child: GlassPane(
      look: GlassLook.night,
      shapes: (size) => [GlassShape(Rect.fromLTWH(20, top, 260, 60), 30)],
      child: const SizedBox.expand(),
    ),
  );

  Future<void> open(WidgetTester tester) async {
    tester.view
      ..physicalSize = const Size(300, 300)
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    deep = ValueNotifier(red);
    over = ValueNotifier(red);
    scroll = ScrollController();
    StripLayer.used = true;
    addTearDown(() => StripLayer.used = false);
    await tester.runAsync(() async {
      GlassBend.ready.value ??= await ui.FragmentProgram.fromAsset(
        'shaders/glass.frag',
      );
    });
    await tester.pumpWidget(
      RepaintBoundary(
        key: key,
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: Stack(
            children: [
              Positioned.fill(
                child: RepaintBoundary(
                  child: ListView(
                    controller: scroll,
                    children: [
                      SizedBox(
                        height: 200,
                        child: RepaintBoundary(
                          child: CustomPaint(painter: _Fill(deep)),
                        ),
                      ),
                      const ColoredBox(
                        color: Color(0xff00ff00),
                        child: SizedBox(height: 900),
                      ),
                    ],
                  ),
                ),
              ),
              pane(20),
              pane(100),
              Positioned(
                left: 0,
                bottom: 0,
                width: 20,
                height: 20,
                child: RepaintBoundary(
                  child: CustomPaint(painter: _Fill(over)),
                ),
              ),
            ],
          ),
        ),
      ),
    );
    await tester.pump();
    StripLayer.taken = 0;
  }

  Future<Color> middle(WidgetTester tester, double y) async {
    final bytes = await tester.runAsync(() async {
      final box =
          key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
      return (await box.toImage()).toByteData();
    });
    final at = (y.toInt() * 300 + 150) * 4;
    return Color.fromARGB(
      bytes!.getUint8(at + 3),
      bytes.getUint8(at),
      bytes.getUint8(at + 1),
      bytes.getUint8(at + 2),
    );
  }

  final skip = !ui.ImageFilter.isShaderFilterSupported;

  testWidgets('a change above the glass keeps every backdrop', (tester) async {
    await open(tester);
    for (final color in [blue, red, blue]) {
      over.value = color;
      await tester.pump();
    }
    expect(StripLayer.taken, 0);
  }, skip: skip);

  testWidgets('a change deep in the page reaches both panes', (tester) async {
    await open(tester);
    final before = await middle(tester, 130);
    expect(before.r, greaterThan(before.b));
    StripLayer.taken = 0;
    deep.value = blue;
    await tester.pump();
    expect(StripLayer.taken, 2);
    for (final y in [50.0, 130.0]) {
      final after = await middle(tester, y);
      expect(after.b, greaterThan(after.r));
    }
  }, skip: skip);

  testWidgets('scrolling reaches both panes', (tester) async {
    await open(tester);
    scroll.jumpTo(200);
    await tester.pump();
    expect(StripLayer.taken, 2);
    for (final y in [50.0, 130.0]) {
      final after = await middle(tester, y);
      expect(after.g, greaterThan(after.r));
    }
  }, skip: skip);

  testWidgets('moving the chosen mark redraws glass over a still page', (
    tester,
  ) async {
    await open(tester);
    final at = ValueNotifier(40.0);
    await tester.pumpWidget(
      RepaintBoundary(
        key: key,
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: Stack(
            fit: StackFit.expand,
            children: [
              const RepaintBoundary(
                child: ColoredBox(color: Color(0xffc08040)),
              ),
              RepaintBoundary(
                child: GlassPane(
                  look: GlassLook.night,
                  motion: at,
                  shapes: (_) => const [
                    GlassShape(Rect.fromLTWH(20, 100, 260, 60), 30),
                  ],
                  mark: (_) =>
                      GlassShape(Rect.fromLTWH(at.value, 104, 80, 52), 26),
                  child: const SizedBox.expand(),
                ),
              ),
            ],
          ),
        ),
      ),
    );
    await tester.pump();
    final apart = await middle(tester, 130);
    StripLayer.taken = 0;
    at.value = 110;
    await tester.pump();
    expect(StripLayer.taken, 0);
    expect(await middle(tester, 130), isNot(apart));
  }, skip: skip);

  testWidgets('closing the page releases every picture', (tester) async {
    var images = 0;
    ui.Image.onCreate = (_) => images++;
    ui.Image.onDispose = (_) => images--;
    addTearDown(() {
      ui.Image.onCreate = null;
      ui.Image.onDispose = null;
    });
    await open(tester);
    for (var step = 1; step < 20; step++) {
      scroll.jumpTo(step * 10);
      await tester.pump();
    }
    expect(images, 4);
    await tester.pumpWidget(const SizedBox());
    expect(images, 0);
  }, skip: skip);
}
