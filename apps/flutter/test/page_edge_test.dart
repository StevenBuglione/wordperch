import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/ground.dart';
import 'package:wordperch_playground/ui/ground_sheet.dart';
import 'package:wordperch_playground/ui/page_edge.dart';
import 'package:wordperch_playground/ui/shades.dart';

void main() {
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
              child: GroundSheet(
                child: PageEdge(canvas: around, wear: worn.add, child: page),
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
        builder: (_, child) => GroundSheet(
          child: PageEdge(
            canvas: paper,
            wear: worn.add,
            shades: shades,
            child: child!,
          ),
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
