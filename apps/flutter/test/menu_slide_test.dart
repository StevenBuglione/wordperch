import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/contents/sheet.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/menu_hold.dart';

import 'support/phone_tour.dart';

const _more = Offset(350, 822);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> read(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body,
  ) => PhoneTour.run(
    tester,
    (tour) async {
      await tour.show(
        ReadingPage(tour.session, tour.book, null, notebook: () {}),
      );
      await tour.settle(20);
      await body(tour);
    },
    screen: const Size(402, 874),
    novel: SampleNovel(),
    settings: const {'reader.layout': 'pages'},
  );

  testWidgets('Hold More, slide to a row and let go opens it', (tester) async {
    await read(tester, (tour) async {
      final finger = await tester.startGesture(_more);
      await tour.settle(8);
      expect(find.byType(MenuHold), findsOneWidget);
      await finger.moveTo(tester.getCenter(find.text('Notebook')));
      await tour.settle(2);
      await finger.moveTo(tester.getCenter(find.text('Contents')));
      await tour.settle(2);
      await finger.up();
      await tour.settle(12);
      expect(find.byType(MenuHold), findsNothing);
      expect(find.byType(ContentsSheet), findsOneWidget);
    });
  });

  testWidgets('Dragging in an open menu moves the choice with the finger', (
    tester,
  ) async {
    await read(tester, (tour) async {
      await tester.tapAt(_more);
      await tour.settle(12);
      final finger = await tester.startGesture(
        tester.getCenter(find.text('Notebook')),
      );
      await tour.settle(2);
      await finger.moveTo(const Offset(60, 200));
      await tour.settle(2);
      await finger.up();
      await tour.settle(12);
      expect(find.byType(MenuHold), findsOneWidget);
      final again = await tester.startGesture(
        tester.getCenter(find.text('Notebook')),
      );
      await tour.settle(2);
      await again.moveTo(tester.getCenter(find.text('Contents')));
      await tour.settle(2);
      await again.up();
      await tour.settle(12);
      expect(find.byType(MenuHold), findsNothing);
      expect(find.byType(ContentsSheet), findsOneWidget);
    });
  });

  testWidgets(
    'Letting go away from the menu leaves it open and picks nothing',
    (tester) async {
      await read(tester, (tour) async {
        final finger = await tester.startGesture(_more);
        await tour.settle(8);
        await finger.moveTo(tester.getCenter(find.text('Notebook')));
        await tour.settle(2);
        await finger.moveTo(const Offset(60, 200));
        await tour.settle(2);
        await finger.up();
        await tour.settle(8);
        expect(find.byType(MenuHold), findsOneWidget);
        expect(find.byType(ContentsSheet), findsNothing);
        await tester.tapAt(const Offset(60, 200));
        await tour.settle(12);
        expect(find.byType(MenuHold), findsNothing);
        expect(find.byType(ContentsSheet), findsNothing);
      });
    },
  );
}
