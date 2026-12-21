import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_timeline.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  for (final d in Display.values.where((v) => !v.couch)) {
    testWidgets(
      '${d.name} Page hides transport, shows on tap and seeks only on drag',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        await t.pumpWidget(ReaderApplication(fixture()));
        await t.pumpAndSettle();
        await click(t, 'Continue reading');
        final body = find.byType(PageBody);
        final r = t.widget<PageBody>(body).reader;
        final origin = t.getRect(body);
        expect(button('Ask'), findsNothing);
        expect(button('Play'), findsNothing);
        expect(button('Display'), findsOneWidget);
        expect(button('More'), findsNothing);
        await t.tapAt(origin.center);
        await t.pump(const Duration(milliseconds: 370));
        await t.pumpAndSettle();
        expect(button('Ask'), findsOneWidget);
        expect(button('Focus'), findsNothing);
        expect(button('X-Ray'), findsOneWidget);
        await click(t, 'Reading mode');
        expect(button('Focus'), findsOneWidget);
        expect(button('Listen'), findsOneWidget);
        expect(button('More'), findsOneWidget);
        final focus = t.getCenter(button('Focus')),
            listen = t.getCenter(button('Listen')),
            page = t.getCenter(button('Page'));
        expect(focus.dy, greaterThan(d.h * .48));
        expect(listen.dx, closeTo(d.w / 2, 1));
        expect(focus.dx, lessThan(listen.dx));
        expect(page.dx, greaterThan(listen.dx));
        expect(t.getCenter(button('Ask')).dy, greaterThan(d.h * .52));
        expect(
          t.getCenter(button('Contents')).dx,
          lessThan(t.getCenter(button('Ask')).dx),
        );
        final display = t.getRect(button('Display').hitTestable());
        final ask = t.getRect(button('Ask').hitTestable());
        expect(display.left, greaterThanOrEqualTo(ask.right));
        expect(display.center.dy, closeTo(ask.center.dy, 1));
        expect(display.right, lessThanOrEqualTo(d.w));
        expect(t.getRect(body), origin);
        final timeline = find.byType(PageTimeline);
        final originalTrack = t.getRect(timeline);
        await t.tap(timeline);
        await t.pumpAndSettle();
        expect(r.offset, 0);
        expect(find.text('Book 0%'), findsOneWidget);
        expect(t.getRect(timeline), originalTrack);
        await t.pump(const Duration(seconds: 3));
        expect(find.text('Book 0%'), findsNothing);
        final box = t.getRect(timeline);
        await t.dragFrom(
          Offset(box.left + 10, box.bottom - 22),
          Offset(box.width * .4, 0),
        );
        await t.pumpAndSettle();
        expect(r.fraction, inInclusiveRange(.33, .52));
        final at = r.offset;
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(button('More'), findsNothing);
        expect(r.offset, at);
        expect(t.getCenter(button('Display')).dx, greaterThan(d.w * .82));
        expect(t.getRect(body), origin);
        r.adjust('layout', 'pages');
        await t.pumpAndSettle();
        await t.sendKeyEvent(LogicalKeyboardKey.pageUp);
        await t.pumpAndSettle();
        final previous = r.visiblePage!.start;
        await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
        await t.pumpAndSettle();
        expect(r.offset, greaterThan(previous));
        final right = r.offset;
        await t.tapAt(Offset(5, origin.center.dy));
        await t.pump(const Duration(milliseconds: 375));
        await t.pumpAndSettle();
        expect(r.offset, previous);
        await t.tapAt(Offset(d.w - 5, origin.center.dy));
        await t.pump(const Duration(milliseconds: 375));
        await t.pumpAndSettle();
        expect(r.offset, right);
        expect(button('More'), findsNothing);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
  for (final name in ['About the book', 'Notebook']) {
    testWidgets('More saves the reading position before opening $name', (
      t,
    ) async {
      var saves = 0;
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            intercept: (q) async {
              if (q.method == 'PUT' && q.url.path.endsWith('/progress')) {
                saves++;
                final offset = (jsonDecode(q.body) as Map)['offset'] as int;
                expect(offset, greaterThan(0));
                return http.Response(
                  jsonEncode({
                    'href': 'a',
                    'offset': offset,
                    'revision': saves,
                  }),
                  200,
                );
              }
              return null;
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      await t.sendKeyEvent(LogicalKeyboardKey.pageDown);
      await t.pumpAndSettle();
      await click(t, 'Reading mode');
      await click(t, 'More');
      await t.tap(find.text(name));
      await t.pumpAndSettle();
      expect(saves, 1);
      expect(find.byType(PageBody), findsNothing);
      expect(
        name == 'Notebook'
            ? find.text('Keep a passage')
            : button('Book actions'),
        findsOneWidget,
      );
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
}
