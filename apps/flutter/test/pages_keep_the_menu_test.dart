import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/settings/phone_feedback.dart';
import 'package:wordperch_playground/reader/wide/column.dart';

import 'support/phone_tour.dart';

typedef _Way = Future<void> Function(PhoneTour tour);

_Way _from(List<String> path, [List<String> then = const []]) => (tour) async {
  await tour.visit(path);
  await tour.settle(20);
  await tour.steps(then);
  await tour.settle(20);
};

const _shelf = <String, Object>{
  'me/shelves/sample': {
    'id': 'sample',
    'name': 'Winter reading',
    'kind': 'collection',
    'mine': true,
    'books': 12,
    'description': '',
  },
};

final Map<String, (String, _Way)> _pages = {
  'reporting a book': (
    'Report a book issue',
    _from(['book', 'test'], ['Book actions', 'Report a book issue']),
  ),
  'adding to a collection': (
    'Add to collection',
    _from(['book', 'test'], ['Book actions', 'Add', 'Add to collection']),
  ),
  'adding to a list': (
    'Add to list',
    _from(['book', 'test'], ['Book actions', 'Add', 'Add to list']),
  ),
  'a new smart shelf': (
    'New smart shelf',
    _from(['library', 'shelves'], ['New smart shelf']),
  ),
  'a new collection': (
    'New collection',
    _from(['library', 'shelves'], ['New collection']),
  ),
  'what is up next': ('Up next', _from(['shelf', 'upnext'])),
  'how notes are kept': (
    'How your notes are kept',
    _from(['notebook'], ['How your notes are kept']),
  ),
  'reading activity': (
    'Reading activity',
    (tour) async {
      await tour.visit(['home']);
      await tour.settle(20);
      await tour.tap('1 h read this week');
      await tour.settle(20);
    },
  ),
  'editing a shelf': (
    'Edit Winter reading',
    _from(['shelf', 'shelf', 'sample', 'Shelf'], ['Edit']),
  ),
  'arranging a shelf': (
    'Arrange',
    _from(['shelf', 'shelf', 'sample', 'Shelf'], ['Arrange']),
  ),
  'export': ('Export', _from(['export'])),
  'suggested changes': ('Suggested changes', _from(['note-suggestions'])),
  'notes to place': ('Review passages', _from(['place-notes', 'test'])),
};

Finder get _menu => find.bySemanticsLabel('Chats').hitTestable();

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: name, value: (title, way)) in _pages.entries) {
    for (final (window, browser) in const [
      (Size(834, 1194), false),
      (Size(1194, 834), false),
      (Size(1440, 900), true),
    ]) {
      testWidgets(
        '$name keeps the menu at $window',
        (tester) => PhoneTour.run(
          tester,
          screen: window,
          browser: browser,
          replies: _shelf,
          (tour) async {
            await way(tour);
            expect(find.text(title).hitTestable(), findsWidgets);
            final route = ModalRoute.of(tour.context)!;
            expect(route.isFirst, isFalse);
            expect(_menu, findsOneWidget);
            await tour.tap('Back');
            await tour.settle(20);
            expect(route.isActive, isFalse);
            expect(_menu, findsOneWidget);
          },
        ),
      );
    }

    testWidgets(
      '$name brings no menu to the phone',
      (tester) => PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        replies: _shelf,
        (tour) async {
          await tour.visit(['home']);
          await way(tour);
          expect(_menu, findsNothing);
        },
      ),
    );
  }

  testWidgets(
    'the message about a book is no wider than words are read',
    (tester) => PhoneTour.run(
      tester,
      screen: const Size(1440, 900),
      browser: true,
      (tour) async {
        await _pages['reporting a book']!.$2(tour);
        final field = find.descendant(
          of: find.byType(PhoneFeedback),
          matching: find.byType(TextField),
        );
        expect(
          tester.getSize(field).width,
          lessThanOrEqualTo(WideColumn.words),
        );
      },
    ),
  );

  testWidgets(
    'the menu leads on from a message about a book',
    (tester) =>
        PhoneTour.run(tester, screen: const Size(1194, 834), (tour) async {
          await _pages['reporting a book']!.$2(tour);
          await tour.tap('Notebook');
          await tour.settle(20);
          expect(find.byType(PhoneFeedback).hitTestable(), findsNothing);
          expect(find.text('All highlights and notes'), findsWidgets);
        }),
  );

  for (final (name, last) in const [
    ('a new smart shelf', 'Show on Home'),
    ('a new collection', 'Share with your household'),
    ('editing a shelf', 'Share with your household'),
    ('export', 'Download'),
    ('how notes are kept', 'Add a rule'),
  ]) {
    testWidgets(
      '$name ends above the bar with the book',
      (tester) => PhoneTour.run(
        tester,
        screen: const Size(1194, 700),
        replies: _shelf,
        (tour) async {
          await _pages[name]!.$2(tour);
          final pages = find.ancestor(
            of: find.text(last),
            matching: find.byType(Scrollable),
          );
          if (pages.evaluate().isNotEmpty) {
            final page = tester.state<ScrollableState>(pages.first).position;
            page.jumpTo(page.maxScrollExtent);
            await tour.settle();
          }
          final bar = find.bySemanticsLabel(RegExp('^Resume The River Gate'));
          expect(
            tester.getRect(find.text(last)).bottom,
            lessThan(tester.getRect(bar.hitTestable().first).top),
          );
        },
      ),
    );
  }
}
