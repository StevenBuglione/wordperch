import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/clock_ink.dart';
import 'package:wordperch_playground/ui/ground.dart';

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
}
