import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, screen) in const [
    ('a phone', Size(402, 874)),
    ('an upright tablet', Size(834, 1194)),
    ('a tablet on its side', Size(1194, 834)),
  ]) {
    for (final panel in const ['Add note', 'Look up', 'Ask', 'Explain']) {
      testWidgets('Back from $panel on picked words finds the page as it was '
          'on $window', (tester) async {
        await PhoneTour.run(tester, screen: screen, (tour) async {
          tester.binding.handleAppLifecycleStateChanged(
            AppLifecycleState.resumed,
          );
          final book = await tour.session.catalog.book('test');
          await tour.show(ReadingPage(tour.session, book, null));
          await tour.settle(40);
          final body = find.byType(PageBody).first;
          final r = tester.widget<PageBody>(body).reader;
          await r.load(2, 900);
          await tour.settle(40);

          String picked() {
            final said = StringBuffer();
            for (final field in tester.stateList<EditableTextState>(
              find.byType(EditableText, skipOffstage: false),
            )) {
              final TextEditingValue(:selection, :text) =
                  field.textEditingValue;
              if (selection.isValid) said.write(selection.textInside(text));
            }
            return '$said'.trim();
          }

          final place = (r.section, r.offset, r.visiblePage);
          await tester.longPressAt(
            Offset(screen.width * .3, screen.height * .5),
          );
          await tour.settle(20);
          final words = picked();
          expect(words, isNotEmpty);
          if (find.text(panel).hitTestable().evaluate().isEmpty) {
            await tester.tap(find.byTooltip('More').last);
            await tour.settle(20);
          }
          await tester.tap(find.text(panel).last);
          await tour.settle(60);
          expect(r.playing, isFalse);
          await tester.binding.handlePopRoute();
          await tour.settle(60);
          expect(find.byType(ReadingPage), findsOneWidget);
          expect((r.section, r.offset, r.visiblePage), place);
          expect(r.playing, isFalse);
          final ended = screen.width < 600 && panel != 'Look up';
          expect(picked(), ended ? isEmpty : words);
          expect(r.openOver.any, !ended);
          if (ended) return;
          await tester.binding.handlePopRoute();
          await tour.settle(20);
          expect(r.openOver.any, isFalse);
          expect(picked(), isEmpty);
          expect(find.byType(ReadingPage), findsOneWidget);
        });
      });
    }
  }
}
