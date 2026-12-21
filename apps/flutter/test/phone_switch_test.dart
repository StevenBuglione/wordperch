import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';

void main() {
  for (final rtl in [false, true]) {
    testWidgets(
      'Phone switch tracks touch without committing early (RTL $rtl)',
      (t) async {
        const title = 'Show labels';
        final changes = <bool>[];
        final slide = Offset(rtl ? -26 : 26, 0);
        var on = false;
        await t.pumpWidget(
          MaterialApp(
            home: Directionality(
              textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
              child: Material(
                child: Center(
                  child: StatefulBuilder(
                    builder: (context, update) =>
                        PhoneToggle(title, on, (next) {
                          changes.add(next);
                          update(() => on = next);
                        }),
                  ),
                ),
              ),
            ),
          ),
        );
        final control = find.byType(PhoneSwitch);
        expect(t.getSize(control), const Size(64, 44));
        expect(find.bySemanticsLabel(title), findsOneWidget);
        Finder thumb() =>
            find.descendant(of: control, matching: find.byType(Container)).last;
        expect(t.getSize(thumb()), const Size(37, 24));
        final origin = t.getCenter(thumb());
        final cancel = await t.startGesture(origin);
        await t.pumpAndSettle();
        expect(t.getSize(thumb()).height, greaterThan(24));
        await cancel.moveBy(slide);
        await t.pump();
        expect((t.getCenter(thumb()) - origin).dx * slide.dx, greaterThan(0));
        await cancel.cancel();
        await t.pumpAndSettle();
        expect(t.getCenter(thumb()), origin);
        final reverse = await t.startGesture(origin);
        await reverse.moveBy(slide);
        await reverse.moveBy(-slide);
        await reverse.up();
        await t.pumpAndSettle();
        expect(changes, isEmpty);
        final commit = await t.startGesture(origin);
        await commit.moveBy(slide);
        expect(changes, isEmpty);
        await commit.up();
        await t.pumpAndSettle();
        expect(changes, [true]);
        expect((t.getCenter(thumb()) - origin).dx.abs(), 23);
        await t.tap(control);
        await t.pumpAndSettle();
        await t.tap(find.text(title));
        await t.pumpAndSettle();
        expect(changes, [true, false, true]);
        await t.drag(control, -slide);
        await t.pumpAndSettle();
        expect(changes, [true, false, true, false]);
      },
    );
  }

  testWidgets(
    'Reduced motion, vertical scrolling and disabled phone switches',
    (t) async {
      final changes = <bool>[];
      Future<void> show(bool enabled) => t.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: const MediaQueryData(disableAnimations: true),
            child: Material(
              child: ListView(
                children: [
                  PhoneToggle('Bold text', true, enabled ? changes.add : null),
                  const SizedBox(height: 1200),
                ],
              ),
            ),
          ),
        ),
      );
      await show(true);
      final control = find.byType(PhoneSwitch);
      final center = t.getCenter(control);
      final drag = await t.startGesture(center);
      await t.pumpAndSettle();
      expect(
        t.getSize(
          find.descendant(of: control, matching: find.byType(Container)).last,
        ),
        const Size(37, 24),
      );
      await drag.moveBy(const Offset(0, -25));
      await drag.moveBy(const Offset(0, -20));
      await drag.up();
      await t.pumpAndSettle();
      expect(t.getCenter(control).dy, lessThan(center.dy));
      await t.ensureVisible(control);
      await show(false);
      await t.tap(control, warnIfMissed: false);
      await t.drag(control, const Offset(-30, 0), warnIfMissed: false);
      await t.pumpAndSettle();
      expect(changes, isEmpty);
    },
  );
}
