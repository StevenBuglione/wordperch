import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/ui/reader_sheet.dart';

Future<void> phone(WidgetTester t, {double height = 530}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(402, 874);
  t.view.padding = const FakeViewPadding(top: 54, bottom: 34);
  addTearDown(t.view.reset);
  await t.pumpWidget(
    MaterialApp(
      home: Scaffold(
        body: Center(
          child: Builder(
            builder: (c) => Column(
              children: [
                TextButton(
                  onPressed: () => toast(c, 'First'),
                  child: const Text('One'),
                ),
                TextButton(
                  onPressed: () => toast(c, 'Second'),
                  child: const Text('Two'),
                ),
                TextButton(
                  onPressed: () => showPanel<void>(
                    c,
                    SizedBox(height: height, child: const Text('Title')),
                  ),
                  child: const Text('Open'),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets(
    'Phone feedback replaces, announces, clears and leaves taps available',
    (t) async {
      await phone(t);
      await t.tap(find.text('One'));
      await t.pumpAndSettle();
      expect(find.text('First'), findsOneWidget);
      expect(find.byType(SnackBar), findsNothing);
      expect(
        find.ancestor(
          of: find.text('First'),
          matching: find.byWidgetPredicate(
            (w) => w is Semantics && w.properties.liveRegion == true,
          ),
        ),
        findsOneWidget,
      );
      await t.tap(find.text('Two'));
      await t.pumpAndSettle();
      expect(find.text('First'), findsNothing);
      expect(find.text('Second'), findsOneWidget);
      await t.pump(const Duration(seconds: 4));
      await t.pumpAndSettle();
      expect(find.text('Second'), findsNothing);
    },
  );
  testWidgets(
    'A slow 14 percent pull on a tall sheet returns without leaving',
    (t) async {
      await phone(t, height: 748);
      await t.tap(find.text('Open'));
      await t.pumpAndSettle();
      final handle = find.byType(SheetGrip);
      final start = t.getTopLeft(handle) + const Offset(165, 27);
      await t.timedDragFrom(
        start,
        const Offset(0, 122),
        const Duration(milliseconds: 580),
      );
      await t.pumpAndSettle();
      expect(handle, findsOneWidget);
      await t.timedDragFrom(
        start,
        const Offset(0, 212),
        const Duration(milliseconds: 580),
      );
      await t.pumpAndSettle();
      expect(handle, findsNothing);
    },
  );

  testWidgets(
    'Slow pull on grip or title closes exactly one sheet, cancelled pull returns',
    (t) async {
      await phone(t);
      for (final dy in [8.0, 39.0]) {
        await t.tap(find.text('Open'));
        await t.pumpAndSettle();
        final handle = find.byType(SheetGrip);
        final start = t.getTopLeft(handle) + Offset(165, dy);
        final drag = await t.startGesture(start);
        await drag.moveBy(const Offset(0, 26));
        await drag.moveBy(const Offset(0, 105));
        await drag.cancel();
        await t.pumpAndSettle();
        expect(handle, findsOneWidget);
        await t.timedDragFrom(
          start,
          const Offset(0, 106),
          const Duration(milliseconds: 560),
        );
        await t.pumpAndSettle();
        expect(handle, findsNothing);
        expect(find.text('Open').hitTestable(), findsOneWidget);
      }
    },
  );
}
