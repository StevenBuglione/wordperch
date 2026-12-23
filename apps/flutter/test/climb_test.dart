import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/climb.dart';

void main() {
  Future<ScrollController> page(
    WidgetTester tester,
    Widget Function(Widget list) wrap,
  ) async {
    final scroll = ScrollController();
    addTearDown(scroll.dispose);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: ClockTap(
          child: wrap(
            SingleChildScrollView(
              controller: scroll,
              child: const SizedBox(height: 3000),
            ),
          ),
        ),
      ),
    );
    scroll.jumpTo(900);
    climb(tester.element(find.byType(ClockTap)));
    await tester.pumpAndSettle();
    return scroll;
  }

  testWidgets('a tap on the clock takes a page to its top', (tester) async {
    expect((await page(tester, (list) => list)).offset, 0);
  });

  testWidgets('an open book keeps its place', (tester) async {
    final book = await page(tester, (list) => KeepsPlace(child: list));
    expect(book.offset, 900);
  });
}
