import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/chats/page.dart';
import 'package:wordperch_playground/reader/collection_chrome.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/front/author_page.dart';
import 'package:wordperch_playground/reader/front/authors_list.dart';
import 'package:wordperch_playground/reader/front/fact_strip.dart';
import 'package:wordperch_playground/reader/front/groups_page.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/front/pushed_page.dart';
import 'package:wordperch_playground/reader/front/series_page.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/reader/wide/ask_field.dart';
import 'package:wordperch_playground/reader/wide/frame.dart';
import 'package:wordperch_playground/reader/wide/room.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _windows = [
  (Size(620, 900), 1.0),
  (Size(834, 1194), 1.0),
  (Size(834, 1194), 1.9),
  (Size(1194, 834), 1.0),
  (Size(1440, 900), 1.0),
  (Size(1440, 900), 1.9),
  (Size(1920, 1080), 1.0),
];

Map<String, Object?> _book(int id, {String status = 'unread'}) => {
  ...FrontServer.book(
    id,
    status: status,
    percent: status == 'finished' ? 100 : 0,
  ),
  'number': id,
};

Future<void> _group(WidgetTester tester, PhoneTour tour, GroupType type) async {
  await tour.visit(['library']);
  await tour.settle(20);
  final shelf = tester.widget<FrontLibrary>(find.byType(FrontLibrary));
  showGroup(
    tester.element(find.byType(FrontLibrary)),
    shelf.session,
    shelf.open,
    type,
    type == GroupType.series ? 'The Harbour' : 'Mae Linden',
  ).ignore();
  await tour.settle(40);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  FrontServer server() => FrontServer([
    _book(1, status: 'finished'),
    for (var id = 2; id < 7; id++) _book(id),
  ]);

  for (final (window, scale) in _windows) {
    for (final type in GroupType.values) {
      testWidgets(
        'a ${type.name} page keeps the wide frame at $window and $scale',
        (tester) => PhoneTour.run(
          tester,
          screen: window,
          textScale: scale,
          replies: {'*': server().call},
          (tour) async {
            await _group(tester, tour, type);
            final face = type == GroupType.series ? SeriesFace : AuthorFace;
            expect(find.byType(face), findsOneWidget);
            expect(
              find.ancestor(
                of: find.byType(face),
                matching: find.byType(WideFrame),
              ),
              findsOneWidget,
            );
            expect(find.byType(ScrollingPhoneBar), findsNothing);
            expect(tester.takeException(), isNull);
            await tester.sendKeyEvent(LogicalKeyboardKey.escape);
            await tour.settle(40);
            expect(find.byType(face), findsNothing);
          },
        ),
      );
    }

    testWidgets(
      'Chats shows where to ask at $window and $scale',
      (tester) =>
          PhoneTour.run(tester, screen: window, textScale: scale, (tour) async {
            await tour.visit(['chats']);
            await tour.settle(40);
            if (find.byType(ChatsPage).hitTestable().evaluate().isEmpty) return;
            final ask = find.byType(AskField).hitTestable();
            expect(ask, findsOneWidget);
            await tester.tap(ask);
            await tour.settle(40);
            expect(find.byType(Composer).hitTestable(), findsOneWidget);
            expect(tester.takeException(), isNull);
          }),
    );
  }

  testWidgets(
    'a pushed list keeps its place when the window changes size',
    (tester) => PhoneTour.run(
      tester,
      screen: const Size(1440, 900),
      replies: {'*': server().call},
      (tour) async {
        await _group(tester, tour, GroupType.series);
        final before = tester.state(find.byType(Scrollable).last);
        final page = tester.element(find.byType(SeriesFace));
        await tester.binding.setSurfaceSize(const Size(560, 900));
        tester.view.physicalSize = const Size(560, 900);
        await tour.settle(40);
        expect(find.byType(WideFrame), findsNothing);
        expect(tester.element(find.byType(SeriesFace)), same(page));
        expect(before.mounted, isTrue);
        await tester.binding.setSurfaceSize(null);
      },
    ),
  );

  for (final (window, edges) in const [
    (Size(834, 1194), FakeViewPadding(top: 24, bottom: 20)),
    (Size(1440, 900), FakeViewPadding.zero),
  ]) {
    testWidgets(
      'the menu and the book bar stay put when a page opens at $window',
      (tester) =>
          PhoneTour.run(tester, screen: window, edges: edges, (tour) async {
            Rect at(Type part) => tester.getRect(find.byType(part).last);
            final menu = window.width > 1400 ? WideMenu : WideTabs;
            if (window.width > 1400) wideMenu.value = true;
            addTearDown(() => wideMenu.value = null);
            await tour.visit(['library']);
            await tour.settle(20);
            final before = [at(ResumeStrip), at(menu)];
            final shelf = tester.element(find.byType(FrontLibrary));
            await tour.show(
              CollectionDock.browse(shelf, const PushedPage(SizedBox.expand())),
            );
            expect(find.byType(WideFrame).hitTestable(), findsOneWidget);
            expect([at(ResumeStrip), at(menu)], before);
          }),
    );
  }

  testWidgets(
    'the facts of a series start where its name starts',
    (tester) => PhoneTour.run(
      tester,
      screen: const Size(1440, 900),
      replies: {
        '*': FrontServer([
          for (var id = 1; id < 7; id++) {..._book(id), 'words': 105000},
        ]).call,
      },
      (tour) async {
        await _group(tester, tour, GroupType.series);
        final label = find.descendant(
          of: find.byType(FactStrip),
          matching: find.byType(Text),
        );
        final name = find.descendant(
          of: find.byType(SeriesFace),
          matching: find.text('The Harbour', findRichText: true),
        );
        expect(
          tester.getTopLeft(label.first).dx,
          moreOrLessEquals(tester.getTopLeft(name.first).dx, epsilon: 2),
        );
      },
    ),
  );

  testWidgets(
    'authors stand two abreast where there is room',
    (tester) => PhoneTour.run(
      tester,
      screen: const Size(1440, 900),
      replies: {
        '*': FrontServer(
          [for (var id = 1; id < 7; id++) _book(id)],
          authors: const ['Mae Linden', 'Ada Reed', 'Tom Hale'],
        ).call,
      },
      (tour) async {
        await tour.visit(['authors']);
        await tour.settle(40);
        expect(find.byType(FrontGroups), findsOneWidget);
        final rows = find.descendant(
          of: find.byType(FrontGroups),
          matching: find.byType(WriterRow),
        );
        expect(
          tester.getTopLeft(rows.at(0)).dy,
          tester.getTopLeft(rows.at(1)).dy,
        );
        expect(tester.takeException(), isNull);
      },
    ),
  );
}
