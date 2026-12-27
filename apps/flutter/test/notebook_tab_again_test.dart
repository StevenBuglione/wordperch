import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/admin/fixed_sheet.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/notebook/stage.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';
import 'support/sample_browser.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [Size(402, 874), Size(1194, 834)]) {
    group('at $window', () {
      late SampleBrowser web;

      Finder tab(String name) => find.bySemanticsLabel(name).hitTestable();

      Future<void> tapTab(PhoneTour tour, String name) async {
        await tour.tester.tap(tab(name).last);
        await tour.settle(40);
      }

      Future<void> run(
        WidgetTester tester,
        Future<void> Function(PhoneTour tour) body,
      ) {
        web = SampleBrowser();
        return PhoneTour.run(tester, screen: window, history: web, body);
      }

      testWidgets('the open Notebook tab leaves its shortcut', (tester) async {
        await run(tester, (tour) async {
          await tour.visit(['highlights']);
          await tour.settle(40);
          expect(web.place.key, 'highlights');
          tester.takeAnnouncements();
          await tapTab(tour, 'Notebook');
          expect(web.place.key, 'notebook');
          expect(
            [for (final one in tester.takeAnnouncements()) one.message],
            ['Notebook'],
          );
          await tapTab(tour, 'Library');
          await tapTab(tour, 'Notebook');
          expect(web.place.key, 'notebook');
        });
      });

      for (final next in const ['Notebook', 'Library']) {
        testWidgets('$next can’t be chosen over a page being '
            'written, and Back keeps its words', (tester) async {
          await run(tester, (tour) async {
            await tour.visit(['notebook']);
            expect(tab(next), findsWidgets);
            final doors = tester
                .widget<NotebookStage>(find.byType(NotebookStage))
                .doors;
            tour.start(openNotePage(tour.context, doors, id: 'trust'));
            await tour.settle(20);
            await tester.tapAt(
              tester.getTopLeft(
                    find
                        .textContaining('Low tide comes', findRichText: true)
                        .first,
                  ) +
                  const Offset(20, 10),
            );
            await tour.settle();
            await tester.enterText(
              find.byType(EditableText),
              'Low tide comes late',
            );
            await tester.pump();
            expect(tab(next), findsNothing);
            await tour.tap('Back');
            await tour.settle(40);
            final desk = doors.session.pages;
            expect(desk.unsent, isFalse);
            expect(
              (await desk.remote.read('trust')).blocks.map((it) => it.text),
              contains('Low tide comes late'),
            );
            expect(tab(next), findsWidgets);
          });
        });
      }

      testWidgets('no tab can be chosen under the reader or a sheet', (
        tester,
      ) async {
        await run(tester, (tour) async {
          expect(tab('Library'), findsWidgets);
          tour.start(showFixedSheet<void>(tour.context, const Text('a sheet')));
          await tour.settle(30);
          expect(find.text('a sheet'), findsOneWidget);
          final before = web.at;
          final under = tester.getCenter(find.bySemanticsLabel('Library').last);
          await tester.tapAt(under);
          await tour.settle(30);
          expect(web.at, before);
          await tester.binding.handlePopRoute();
          await tour.settle(30);
          await tour.visit(['reader', tour.book.id]);
          await tour.settle(40);
          expect(find.byType(ReadingPage), findsOneWidget);
          expect(tab('Library'), findsNothing);
        });
      });
    });
  }
}
