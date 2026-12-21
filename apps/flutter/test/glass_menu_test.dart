import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/menu_button.dart';

final menu = find.byType(GlassMenuReveal);

Future<List<int>> open(
  WidgetTester t, {
  double top = 82,
  double left = 345,
  double keyboard = 0,
  int count = 1,
  bool rtl = false,
  bool reduce = false,
}) async {
  final picked = <int>[];
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(402, 874);
  addTearDown(t.view.reset);
  await t.pumpWidget(
    MaterialApp(
      builder: (context, child) => Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: MediaQuery(
          data: MediaQuery.of(context).copyWith(
            viewPadding: const EdgeInsets.fromLTRB(20, 54, 21, 34),
            viewInsets: EdgeInsets.only(bottom: keyboard),
            disableAnimations: reduce,
          ),
          child: child!,
        ),
      ),
      home: Scaffold(
        resizeToAvoidBottomInset: false,
        body: Stack(
          children: [
            Positioned(
              left: left,
              top: top,
              child: GlassMenuButton<int>(
                label: 'Choices',
                choose: picked.add,
                items: [
                  const GlassMenuItem<int>.submenu('Options', null, [
                    GlassMenuItem(0, 'Nested', null),
                  ]),
                  for (var i = 1; i <= count; i++)
                    GlassMenuItem(i, 'Row $i', null, checked: i == 1),
                ],
                child: const SizedBox.square(
                  dimension: 44,
                  child: Icon(Icons.more_horiz),
                ),
              ),
            ),
          ],
        ),
      ),
    ),
  );
  await t.tap(find.byIcon(Icons.more_horiz));
  await t.pumpAndSettle();
  return picked;
}

void main() {
  testWidgets('Outside tap dismisses a nested menu, system Back retreats', (
    t,
  ) async {
    final picked = await open(t);
    await t.tap(find.text('Options'));
    await t.pumpAndSettle();
    expect(find.text('Nested'), findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(find.text('Row 1'), findsOneWidget);
    await t.tap(find.text('Options'));
    await t.pumpAndSettle();
    await t.tapAt(const Offset(30, 100));
    await t.pumpAndSettle();
    expect(menu, findsNothing);
    expect(picked, isEmpty);
  });
  testWidgets('Phone popup respects safe edges and flips above the keyboard', (
    t,
  ) async {
    await open(t, top: 460, keyboard: 320);
    expect(t.getRect(menu).bottomRight, const Offset(381, 452));
    await t.tapAt(const Offset(30, 100));
    await t.pumpAndSettle();
    expect(menu, findsNothing);
  });
  testWidgets('RTL popup uses leading edge of left trigger in reduced motion', (
    t,
  ) async {
    await open(t, left: 0, rtl: true, reduce: true);
    expect(t.getRect(menu).topLeft, const Offset(20, 134));
    expect(t.widget<GlassMenuReveal>(menu).animation.isCompleted, isTrue);
    await t.tap(find.text('Options'));
    await t.pumpAndSettle();
    expect(find.text('Nested'), findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(find.text('Row 1'), findsOneWidget);
  });
  testWidgets('Scrolling long menus and reversing never dismisses mid-list', (
    t,
  ) async {
    final picked = await open(t, count: 35);
    expect(t.getRect(menu), const Rect.fromLTRB(113, 54, 381, 840));
    await t.drag(menu, const Offset(0, -500));
    await t.pumpAndSettle();
    await t.timedDrag(
      menu,
      const Offset(0, 90),
      const Duration(milliseconds: 300),
    );
    await t.pumpAndSettle();
    expect(menu, findsOneWidget);
    Scrollable.of(t.element(find.text('Options'))).position.jumpTo(0);
    await t.pumpAndSettle();
    await t.drag(find.text('Row 1'), const Offset(0, 100));
    await t.pumpAndSettle();
    expect(menu, findsNothing);
    expect(picked, isEmpty);
  });
  testWidgets('Cancelled pull retains the popup and a later tap selects once', (
    t,
  ) async {
    final picked = await open(t);
    final gesture = await t.startGesture(t.getCenter(find.text('Row 1')));
    await gesture.moveBy(const Offset(0, 80));
    await gesture.cancel();
    await t.pumpAndSettle();
    expect(menu, findsOneWidget);
    await t.tap(find.text('Row 1'));
    await t.pumpAndSettle();
    expect(picked, [1]);
  });
}
