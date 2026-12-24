import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/menu_drop.dart';
import 'package:wordperch_playground/reader/settings/phone_choice.dart';
import 'package:wordperch_playground/ui/growing_glass.dart';
import 'package:wordperch_playground/ui/menu_motion.dart';
import 'package:wordperch_playground/ui/menu_source.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

const _screen = Size(402, 874);

Widget _page({bool still = false}) => MaterialApp(
  builder: (context, child) => MediaQuery(
    data: MediaQuery.of(context).copyWith(disableAnimations: still),
    child: child!,
  ),
  home: ToneScope(
    Tones.phoneDark,
    child: Material(
      child: Column(
        children: [
          const SizedBox(height: 200),
          for (final name in ['Theme', 'Language'])
            PhoneChoice<int>(name, {0: '$name one', 1: '$name two'}, 0, (_) {}),
        ],
      ),
    ),
  ),
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('a label glass thins out before the label is back in place', () {
    final run = AnimationController(vsync: const TestVSync(), value: 1);
    addTearDown(run.dispose);
    double after(MenuMotion motion, int ms) {
      run.value = 1 - ms / MenuDrop.closes.time.inMilliseconds;
      return motion.presence;
    }

    final motion = MenuMotion(joined: true, plain: true)..shown = run;
    motion.close();
    expect(after(motion, 100), 1);
    expect(after(motion, 180), closeTo(.5, .01));
    expect(after(motion, 240), closeTo(0, .001));
  });

  GrowingGlass glass(WidgetTester tester) =>
      tester.widget(find.byType(GrowingGlass));

  Rect seen(WidgetTester tester) {
    final found = find.byType(GrowingGlass);
    return glass(
      tester,
    ).shape(tester.getSize(found)).outerRect.shift(tester.getTopLeft(found));
  }

  double label(WidgetTester tester) => tester
      .widget<Opacity>(
        find
            .descendant(
              of: find.byType(MenuLabel).first,
              matching: find.byType(Opacity),
            )
            .first,
      )
      .opacity;

  Future<void> page(WidgetTester tester, {bool still = false}) async {
    tester.view
      ..physicalSize = _screen
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(_page(still: still));
    await tester.pumpAndSettle();
  }

  testWidgets('a label becomes the menu that opens from it', (tester) async {
    await page(tester);
    final place = tester.getRect(find.byType(MenuLabel).first);
    expect(place.width, lessThan(200));

    await tester.tap(find.text('Theme one'));
    await tester.pump();
    await tester.pump();
    expect(seen(tester).center, offsetMoreOrLessEquals(place.center));
    expect(glass(tester).presence!(), 0);
    expect(label(tester), 0);

    await tester.pump(const Duration(milliseconds: 60));
    expect(glass(tester).presence!(), 1);
    await tester.pumpAndSettle();
    final open = seen(tester);
    expect(open.top, moreOrLessEquals(place.top, epsilon: 1));
    expect(open.width, 250);
    expect(open.contains(place.center), isTrue);

    await tester.tapAt(const Offset(40, 800));
    await tester.pumpAndSettle();
    expect(find.byType(GrowingGlass), findsNothing);
    expect(label(tester), 1);
  });

  testWidgets('with Reduce Motion the label and the menu cross-fade', (
    tester,
  ) async {
    await page(tester, still: true);
    await tester.tap(find.text('Theme one'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    final shown = glass(tester).presence!();
    expect(shown, inExclusiveRange(0, 1));
    expect(label(tester), moreOrLessEquals(1 - shown, epsilon: .01));
    await tester.pumpAndSettle();
    expect(seen(tester).width, 250);
  });
}
