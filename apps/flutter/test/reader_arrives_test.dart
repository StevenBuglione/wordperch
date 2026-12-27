import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/page_text.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('words that come while the page moves in are seen at once', (
    tester,
  ) async {
    var slow = false;
    final replies = <String, Object>{
      '*': (http.BaseRequest request) async {
        if (slow && request.url.path.contains('/editions/')) {
          await Future<void>.delayed(const Duration(milliseconds: 40));
        }
        return null;
      },
    };
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: replies,
      (tour) async {
        await tour.settle();
        await tester.tap(find.byType(CoverPress).hitTestable().first);
        await tour.settle();
        slow = true;
        await tester.tap(
          find
              .byWidgetPredicate(
                (it) => it is Text && (it.data ?? '').startsWith('Resume'),
              )
              .hitTestable()
              .first,
        );
        var empty = 0, pictures = 0;
        for (var i = 0; i < 60; i++) {
          await tester.pump(const Duration(milliseconds: 16));
          final page = find.byType(ReadingPage);
          if (page.evaluate().isEmpty) continue;
          final route = ModalRoute.of(tester.element(page))!;
          if (route.animation!.status != AnimationStatus.forward) continue;
          final words = find.descendant(
            of: page,
            matching: find.byType(PageText),
          );
          final pictured = tester
              .widgetList<SnapshotWidget>(
                find.ancestor(of: page, matching: find.byType(SnapshotWidget)),
              )
              .any((it) => it.controller.allowSnapshotting);
          if (words.evaluate().isEmpty) {
            empty++;
            expect(pictured, isFalse, reason: 'an empty page, frame $i');
          } else if (pictured) {
            pictures++;
          }
        }
        expect(empty, greaterThan(2));
        expect(pictures, greaterThan(2));
      },
    );
  });
}
