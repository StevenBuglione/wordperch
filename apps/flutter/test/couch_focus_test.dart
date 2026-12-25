import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/ui/couch/standing.dart';

import 'support/couch.dart';

const _fill = ValueKey('focus-fill');

void main() {
  testWidgets('one thing is lit from the start, white with dark ink', (
    tester,
  ) async {
    final couch = await Couch.page(
      tester,
      Column(
        children: [
          action('Other', null, () {}, tv: true),
          action('Resume', null, () {}, tv: true, primary: true, first: true),
        ],
      ),
    );
    expect(couch.lit, ['Resume']);
    expect(find.byKey(_fill), findsOneWidget);
    Color ink(String name) =>
        tester.widget<Text>(find.text(name)).style!.color!;
    expect(ink('Resume'), Tones.focused.ink);
    expect(ink('Other'), Tones.dark.ink);
    await couch.press(Remote.arrowUp);
    expect(couch.lit, ['Other']);
    expect(ink('Resume'), Tones.dark.ink);
    expect(find.byKey(_fill), findsOneWidget);
  });

  testWidgets('something is lit even when no page asked for it', (
    tester,
  ) async {
    final couch = await Couch.page(
      tester,
      Column(children: [action('Only', null, () {}, tv: true)]),
    );
    expect(couch.lit, ['Only']);
  });

  testWidgets('content that arrives late takes over from the stand-in', (
    tester,
  ) async {
    final late = ValueNotifier(false);
    final couch = await Couch.page(
      tester,
      Column(
        children: [
          action('Tab', null, () {}, tv: true),
          ValueListenableBuilder(
            valueListenable: late,
            builder: (_, shown, _) => shown
                ? action('Resume', null, () {}, tv: true, first: true)
                : const SizedBox(),
          ),
        ],
      ),
    );
    expect(couch.lit, ['Tab']);
    late.value = true;
    await couch.settle();
    expect(couch.lit, ['Resume']);
  });

  testWidgets('OK opens once, and held it opens the menu instead', (
    tester,
  ) async {
    var opened = 0, menus = 0;
    final couch = await Couch.page(
      tester,
      Press(
        'Cover',
        () => opened++,
        const SizedBox.square(dimension: 200),
        onLongPress: () => menus++,
        look: FocusLook.lift,
        first: true,
      ),
    );
    await couch.press(Remote.select);
    expect((opened, menus), (1, 0));
    await couch.holdOk();
    expect((opened, menus), (1, 1));
    await couch.press(Remote.contextMenu);
    expect((opened, menus), (1, 2));
    await couch.hold(Remote.select, 30);
    expect((opened, menus), (1, 3));
  });

  testWidgets('OK held on a plain button runs it only once', (tester) async {
    var runs = 0;
    final couch = await Couch.page(
      tester,
      action('Next', null, () => runs++, tv: true, first: true),
    );
    await couch.hold(Remote.select, 20);
    expect(runs, 1);
  });

  testWidgets('a focused row is never left past the edge', (tester) async {
    final couch = await Couch.page(
      tester,
      ListView(
        children: [
          for (var i = 0; i < 40; i++)
            action('Row $i', null, () {}, tv: true, first: i == 0),
        ],
      ),
    );
    await couch.press(Remote.arrowDown, 24);
    expect(couch.focused, 'Row 24');
    expect(couch.place.bottom, lessThan(1080 - 62));
    expect(couch.place.top, greaterThan(62));
    await couch.press(Remote.arrowUp, 24);
    expect(couch.focused, 'Row 0');
    expect(couch.place.top, greaterThanOrEqualTo(0));
  });
}
