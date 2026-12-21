import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/phone_print_strip.dart';

void main() {
  test('The page strip only retains a short window of loaded pages', () {
    final previews = PagePreviews();
    addTearDown(previews.dispose);
    for (var i = 0; i < 12; i++) {
      previews.remember(i, Uint8List(10));
    }
    expect(previews[2], isNull);
    expect(previews[3], isNotNull);
    for (var i = 12; i < 16; i++) {
      previews.remember(i, Uint8List(2 << 20));
    }
    expect(previews[12], isNull);
    expect(previews[13], isNotNull);
    previews.remember(16, Uint8List(3 << 20));
    expect(previews[16], isNull);
  });

  for (final rtl in [false, true]) {
    testWidgets(
      'Page strip respects reading order and only commits on release, rtl=$rtl',
      (t) async {
        final previews = PagePreviews();
        addTearDown(previews.dispose);
        final selected = <int>[];
        await t.pumpWidget(
          MaterialApp(
            home: Directionality(
              textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
              child: Center(
                child: SizedBox(
                  width: 225,
                  child: PhonePrintStrip(
                    count: 512,
                    current: 173,
                    previews: previews,
                    go: selected.add,
                  ),
                ),
              ),
            ),
          ),
        );
        final strip = find.byType(PhonePrintStrip);
        final frame = t.getRect(strip);
        expect(frame.height, greaterThanOrEqualTo(44));
        final edge = rtl
            ? frame.centerLeft + const Offset(.1, 0)
            : frame.centerRight - const Offset(.1, 0);
        final drag = await t.startGesture(frame.center);
        await drag.moveTo(edge);
        await t.pump();
        expect(selected, isEmpty);
        await drag.cancel();
        await t.pumpAndSettle();
        expect(selected, isEmpty);
        final commit = await t.startGesture(frame.center);
        await commit.moveTo(edge);
        await t.pump();
        expect(selected, isEmpty);
        await commit.up();
        await t.pumpAndSettle();
        expect(selected, [511]);
        await t.tapAt(frame.center * 2 - edge);
        expect(selected, [511, 0]);
        final focus = t.widget<Focus>(
          find.descendant(of: strip, matching: find.byType(Focus)).first,
        );
        expect(focus.onKeyEvent, isNotNull);
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pumpAndSettle();
        await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
        expect(selected.last, rtl ? 172 : 174);
      },
    );
  }
}
