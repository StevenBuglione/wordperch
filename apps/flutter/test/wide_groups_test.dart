import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/chats/page.dart';
import 'package:wordperch_playground/reader/collection_chrome.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/front/author_page.dart';
import 'package:wordperch_playground/reader/front/fact_strip.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/front/pushed_page.dart';
import 'package:wordperch_playground/reader/front/series_page.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/reader/wide/ask_field.dart';
import 'package:wordperch_playground/reader/wide/beside.dart';
import 'package:wordperch_playground/reader/wide/frame.dart';
import 'package:wordperch_playground/reader/wide/groups.dart';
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

  for (final window in const [
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
  ]) {
    testWidgets(
      'the list of authors stays beside the chosen one at $window',
      (tester) => PhoneTour.run(
        tester,
        screen: window,
        replies: {
          '*': FrontServer(
            [for (var id = 1; id < 7; id++) _book(id)],
            authors: const ['Mae Linden', 'Ada Reed', 'Tom Hale'],
          ).call,
        },
        (tour) async {
          await tour.visit(['authors']);
          await tour.settle(40);
          expect(find.byType(WideGroups), findsOneWidget);
          Finder line(String name) => find.byWidgetPredicate(
            (one) => one is ListLine && one.name == name,
          );
          bool chosen(String name) =>
              tester.widget<ListLine>(line(name)).chosen;
          final page = find.byType(AuthorFace);
          expect(page, findsOneWidget);
          expect(
            tester.getRect(line('Tom Hale')).right,
            lessThanOrEqualTo(tester.getRect(page).left),
          );
          await tester.tap(line('Tom Hale'));
          await tour.settle(40);
          expect(chosen('Tom Hale'), isTrue);
          expect(chosen('Mae Linden'), isFalse);
          expect(
            find.descendant(of: page, matching: find.text('Tom Hale')),
            findsWidgets,
          );

          await tester.sendKeyEvent(LogicalKeyboardKey.slash);
          await tour.settle();
          tester.testTextInput.enterText('ada');
          await tour.settle();
          expect(line('Ada Reed'), findsOneWidget);
          expect(line('Mae Linden'), findsNothing);
          await tester.testTextInput.receiveAction(TextInputAction.done);
          await tour.settle();
          expect(chosen('Ada Reed'), isTrue);
          await tester.sendKeyEvent(LogicalKeyboardKey.slash);
          await tour.settle();
          await tester.sendKeyEvent(LogicalKeyboardKey.escape);
          await tour.settle();
          expect(line('Mae Linden'), findsOneWidget);
          expect(tester.takeException(), isNull);
        },
      ),
    );
  }
}
