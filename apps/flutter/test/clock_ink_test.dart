import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/settings/route.dart';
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
            show: (clock, _) => shown.add(clock),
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

  testWidgets('the page behind Settings stays behind the clock', (
    tester,
  ) async {
    final shown = <Brightness>[];
    const behind = ValueKey('behind');
    final keeper = GlobalKey<NavigatorState>();
    await tester.pumpWidget(
      MediaQuery(
        data: const MediaQueryData(
          size: Size(390, 844),
          padding: EdgeInsets.only(top: 60),
        ),
        child: MaterialApp(
          navigatorKey: keeper,
          builder: (_, child) => ClockInk(
            resting: Brightness.dark,
            show: (clock, _) => shown.add(clock),
            child: child!,
          ),
          home: const ToneGround(Colors.white, key: behind),
        ),
      ),
    );
    await tester.pump();
    expect(shown.last, Brightness.dark);
    keeper.currentState!.push(
      SettingsDetail<void>(
        builder: (_) => const ToneGround(Colors.white),
        reduced: true,
      ),
    );
    await tester.pumpAndSettle();
    expect(shown.last, Brightness.dark);
    expect(find.byKey(behind), findsOneWidget);
  });
}
