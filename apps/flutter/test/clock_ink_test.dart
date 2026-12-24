import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/clock_ink.dart';
import 'package:wordperch_playground/ui/ground.dart';
import 'package:wordperch_playground/ui/shades.dart';

void main() {
  test('the clock keeps its colour until what is behind it hides it', () {
    const light = Brightness.light, dark = Brightness.dark;
    expect(clockInk([0, 0, 0, 0], light), light);
    expect(clockInk([.95, .95, .9, .9], light), dark);
    expect(clockInk([.95, .95, .9, .9], dark), dark);
    expect(clockInk([.02, .02, .01, .01], dark), light);
    expect(clockInk([.02, .02, .9, .9], dark), dark);
    expect(clockInk([.95, .95, 0, 0], light), light);
  });

  testWidgets('the clock reads the front of the page as it moves', (
    tester,
  ) async {
    final shown = <Brightness>[];
    final scroll = ScrollController();
    addTearDown(scroll.dispose);
    Widget band(double light) => Grounded(
      PlainGround(light),
      child: const SizedBox(height: 700, width: 800),
    );
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: MediaQuery(
          data: const MediaQueryData(padding: EdgeInsets.only(top: 60)),
          child: ClockInk(
            resting: Brightness.light,
            show: shown.add,
            child: SingleChildScrollView(
              controller: scroll,
              child: Column(children: [band(0), band(1), band(0)]),
            ),
          ),
        ),
      ),
    );
    expect(shown.last, Brightness.light);
    scroll.jumpTo(690);
    await tester.pump();
    expect(shown.last, Brightness.dark);
    scroll.jumpTo(0);
    await tester.pump();
    expect(shown.last, Brightness.light);
  });

  testWidgets('the page shown gives its colour to what surrounds it', (
    tester,
  ) async {
    const canvas = Color(0xff151518), paper = Color(0xfff4f1ea);
    const black = Color(0xff000000), sheet = Color(0xff1c1c1f);
    final worn = <Color>[];
    Future<void> show(Widget page, {double clock = 0, Color around = canvas}) =>
        tester.pumpWidget(
          Directionality(
            textDirection: TextDirection.ltr,
            child: MediaQuery(
              data: MediaQueryData(padding: EdgeInsets.only(top: clock)),
              child: ClockInk(
                resting: Brightness.light,
                show: (_) {},
                canvas: around,
                wear: worn.add,
                child: page,
              ),
            ),
          ),
        );
    Widget surface(Color color) => PhysicalModel(
      color: color,
      child: const SizedBox.expand(child: ColoredBox(color: Color(0x00000000))),
    );
    await show(const SizedBox.expand());
    expect(worn, [canvas]);
    await show(const ToneGround(paper, child: SizedBox.expand()));
    expect(worn, [canvas, paper]);
    await tester.pump();
    expect(worn, [canvas, paper]);
    await show(surface(black));
    expect(worn.last, black);
    await show(const SizedBox.expand());
    expect(worn.last, black);
    await show(const SizedBox.expand(), around: paper);
    expect(worn.last, paper);
    final halves = Column(
      children: [
        Expanded(child: surface(black)),
        Expanded(child: surface(sheet)),
      ],
    );
    await show(halves);
    expect(worn.last, black);
    await show(halves, clock: 62);
    expect(worn.last, sheet);
  });

  testWidgets('what a sheet dims is dimmed around the page too', (
    tester,
  ) async {
    const paper = Color(0xfff4f1ea), sheet = Color(0xff1c1c1f);
    final worn = <Color>[];
    final shades = Shades();
    await tester.pumpWidget(
      MaterialApp(
        navigatorObservers: [shades],
        builder: (_, child) => ClockInk(
          resting: Brightness.dark,
          show: (_) {},
          canvas: paper,
          wear: worn.add,
          shades: shades,
          child: child!,
        ),
        home: const ToneGround(paper, child: SizedBox.expand()),
      ),
    );
    await tester.pump();
    expect(worn.last, paper);
    Future<void> open(double height) async {
      unawaited(
        showModalBottomSheet<void>(
          context: tester.element(find.byType(ToneGround)),
          isScrollControlled: true,
          barrierColor: const Color(0x80000000),
          backgroundColor: sheet,
          shape: const RoundedRectangleBorder(),
          constraints: const BoxConstraints(minWidth: 800),
          builder: (_) => SizedBox(height: height, width: double.infinity),
        ),
      );
      await tester.pumpAndSettle();
      await tester.pump();
    }

    Future<void> close() async {
      tester.state<NavigatorState>(find.byType(Navigator)).pop();
      await tester.pumpAndSettle();
      await tester.pump();
      expect(worn.last, paper);
    }

    await open(200);
    expect(
      worn.last.computeLuminance(),
      closeTo(
        Color.alphaBlend(const Color(0x80000000), paper).computeLuminance(),
        .01,
      ),
    );
    await close();
    await open(600);
    expect(worn.last, sheet);
    await close();
    unawaited(
      showGeneralDialog<void>(
        context: tester.element(find.byType(ToneGround)),
        pageBuilder: (_, _, _) => const Listener(
          behavior: HitTestBehavior.opaque,
          child: SizedBox.expand(),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.pump();
    expect(worn.last, isNot(paper));
    await close();
  });
}
