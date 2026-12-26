import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/home_page.dart';
import 'package:wordperch_playground/reader/front/home_sections.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

Map<String, Object?> _book(int id) => {
  'id': '$id',
  'title': 'Tide $id',
  'author': 'Mae Linden',
  'library': 'Books',
  'progressPercent': 0,
  'coverPath': '/x',
  'coverState': 'none',
};

List<Map<String, Object?>> _books(int from) => [
  for (var id = from; id < from + 12; id++) _book(id),
];

Map<String, Object?> _row(String id, int from) => {
  'id': id,
  'title': id,
  'why': '',
  'lead': false,
  'books': _books(from),
};

FrontServer _server() => FrontServer(
  FrontServer.shelf(12),
  home: {
    'featured': _book(1),
    'reading': [_book(1)],
    'books': _books(1),
    'shelves': [
      _row('authors', 20),
      _row('short', 40),
      _row('shelf', 60),
      _row('because', 80),
    ],
  },
  minutes: const [0, 0, 0, 0, 0, 0, 0],
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [Size(402, 874), Size(1194, 834)]) {
    group('at $screen', () {
      Finder within(Finder place) =>
          find.descendant(of: place, matching: find.byType(Scrollable));

      ScrollPosition page(WidgetTester tester) => tester
          .stateList<ScrollableState>(within(find.byType(FrontHome)))
          .map((state) => state.position)
          .firstWhere((position) => position.axis == Axis.vertical);

      ScrollPosition shelf(WidgetTester tester, Finder which) =>
          tester.state<ScrollableState>(within(which)).position;

      final first = find.byType(HomeShelf).first;
      final last = find.byType(HomeShelf).last;

      Future<void> tab(PhoneTour tour, String name) async {
        await tour.tester.tap(find.bySemanticsLabel(name).hitTestable().last);
        await tour.settle(60);
      }

      Future<void> run(
        WidgetTester tester,
        Future<void> Function(PhoneTour tour) body, {
        bool still = false,
      }) async {
        if (still) {
          tester.platformDispatcher.accessibilityFeaturesTestValue =
              const FakeAccessibilityFeatures(disableAnimations: true);
          addTearDown(
            tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
          );
        }
        final server = _server();
        await PhoneTour.run(
          tester,
          screen: screen,
          replies: {'*': server.call},
          (tour) async {
            await tester.scrollUntilVisible(
              first,
              200,
              scrollable: within(find.byType(FrontHome)).first,
            );
            await tour.settle();
            shelf(tester, first).jumpTo(260);
            final above = tester.widget<HomeShelf>(first).title;
            page(tester).jumpTo(page(tester).maxScrollExtent);
            await tour.settle();
            shelf(tester, last).jumpTo(180);
            await tour.settle();
            expect(tester.widget<HomeShelf>(last).title, isNot(above));
            await body(tour);
          },
        );
      }

      Future<void> atTheirStart(PhoneTour tour) async {
        final tester = tour.tester;
        expect(page(tester).pixels, 0);
        final seen = <String>{};
        final end = page(tester).maxScrollExtent;
        for (var at = 0.0; at <= end + 300; at += 300) {
          page(tester).jumpTo(at.clamp(0, page(tester).maxScrollExtent));
          await tour.settle(4);
          for (final one in tester.widgetList<HomeShelf>(
            find.byType(HomeShelf),
          )) {
            seen.add(one.title);
            expect(shelf(tester, find.byWidget(one)).pixels, 0);
          }
        }
        expect(seen.length, greaterThan(2));
      }

      testWidgets('Home again brings every shelf back to its start', (
        tester,
      ) async {
        await run(tester, (tour) async {
          tester.takeAnnouncements();
          await tab(tour, 'Home');
          expect(
            [for (final one in tester.takeAnnouncements()) one.message],
            ['Home, top'],
          );
          await atTheirStart(tour);
        });
      });

      testWidgets('so it does with Reduce Motion', (tester) async {
        await run(tester, still: true, (tour) async {
          await tab(tour, 'Home');
          await atTheirStart(tour);
        });
      });

      testWidgets('another tab and back keeps the shelves where they were', (
        tester,
      ) async {
        await run(tester, (tour) async {
          await tab(tour, 'Library');
          await tab(tour, 'Home');
          expect(shelf(tester, last).pixels, 180);
          page(tester).jumpTo(0);
          await tour.settle();
          await tester.scrollUntilVisible(
            first,
            200,
            scrollable: within(find.byType(FrontHome)).first,
          );
          await tour.settle();
          expect(shelf(tester, first).pixels, 260);
        });
      });
    });
  }
}
