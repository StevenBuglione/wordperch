import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_dock.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [Size(402, 874), Size(874, 402)]) {
    testWidgets(
      'the reading dock is real glass over the text at '
      '${screen.width.round()} by ${screen.height.round()}',
      (tester) => PhoneTour.run(
        tester,
        screen: screen,
        settings: const {'reader.layout': 'scroll'},
        (tour) async {
          tester.binding.handleAppLifecycleStateChanged(
            AppLifecycleState.resumed,
          );
          final book = await tour.session.catalog.book('test');
          await tour.show(ReadingPage(tour.session, book, null));
          await tour.settle(40);
          if (find.byType(ReadingDock).evaluate().isEmpty) {
            await tester.tapAt(tester.getCenter(find.byType(PageBody)));
            await tour.settle(24);
          }
          expect(find.byType(ReadingDock), findsOneWidget);
          expect(
            find.descendant(
              of: find.byType(ReadingDock),
              matching: find.byType(GlassPane),
            ),
            findsWidgets,
          );
        },
      ),
    );
  }
}
