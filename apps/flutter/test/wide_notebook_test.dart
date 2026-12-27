import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/notebook/journal.dart';
import 'package:wordperch_playground/reader/notebook/page/pairs.dart';
import 'package:wordperch_playground/reader/notebook/page/picture.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/notebook/stage.dart';
import 'package:wordperch_playground/reader/wide/beside.dart';
import 'package:wordperch_playground/ui/stage/edge_words.dart' show StageArea;
import 'package:wordperch_playground/ui/stage/look.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Finder line(String name) =>
      find.byWidgetPredicate((one) => one is ListLine && one.name == name);

  for (final window in const [
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
  ]) {
    testWidgets(
      'one book or page at a time is chosen beside the list at $window',
      (tester) => PhoneTour.run(tester, screen: window, (tour) async {
        List<String> chosen() => [
          for (final one in tester.widgetList<ListLine>(find.byType(ListLine)))
            if (one.chosen) one.name,
        ];
        Future<void> choose(String name) async {
          await tester.ensureVisible(line(name));
          await tester.tap(line(name));
          await tour.settle(40);
        }

        await tour.visit(['notebook']);
        await tour.settle(30);
        expect(chosen(), ['The River Gate']);
        expect(
          tester.getRect(line('Orchard')).right,
          lessThanOrEqualTo(tester.getRect(find.byType(JournalPage)).left),
        );

        await choose('Orchard');
        expect(chosen(), ['Orchard']);

        await choose('The shape of a bay');
        expect(chosen(), ['The shape of a bay']);
        expect(find.byType(NotePageView), findsOneWidget);
        await choose('Tides as a clock');
        expect(chosen(), ['Tides as a clock']);
        expect(
          find.byType(NotePageView, skipOffstage: false),
          findsOneWidget,
          reason: 'one page replaces the other',
        );

        await tester.binding.handlePopRoute();
        await tour.settle(40);
        expect(find.byType(NotePageView), findsNothing);
        expect(find.byType(JournalPage), findsOneWidget);
        await tester.dragFrom(
          tester.getCenter(find.byType(ListLine).at(3)),
          const Offset(0, 400),
        );
        await tour.settle();
        expect(chosen(), ['The River Gate']);
        expect(tester.takeException(), isNull);
      }),
    );
  }

  testWidgets(
    'a note opened over a wide window keeps its lines short enough to read',
    (tester) =>
        PhoneTour.run(tester, screen: const Size(1440, 900), (tour) async {
          await tour.visit(['notebook']);
          final doors = tester
              .widget<NotebookStage>(find.byType(NotebookStage))
              .doors;
          tour.start(openNotePage(tour.context, doors, id: 'hours'));
          await tour.settle(30);
          final card = tester.getRect(find.byType(PagePairs));
          expect(card.width, lessThanOrEqualTo(780));
          expect(card.center.dx, moreOrLessEquals(720, epsilon: 1));
          expect(tester.takeException(), isNull);
        }),
  );

  testWidgets(
    'a drawing on a wide page stands under the words, not at the window edge',
    (tester) =>
        PhoneTour.run(tester, screen: const Size(1440, 900), (tour) async {
          await tour.visit(['notebook']);
          final doors = tester
              .widget<NotebookStage>(find.byType(NotebookStage))
              .doors;
          tour.start(openNotePage(tour.context, doors, id: 'trust'));
          await tour.settle(30);
          final drawn = tester.getRect(
            find.descendant(
              of: find.byType(PagePicture),
              matching: find.byType(StageArea),
            ),
          );
          expect(drawn.width, lessThanOrEqualTo(780 + 2 * StageLook.margin));
          expect(drawn.left, greaterThan(300));
          expect(tester.takeException(), isNull);
        }),
  );
}
