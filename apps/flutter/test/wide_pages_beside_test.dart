import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chats/actions.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/wide/beside.dart';
import 'package:wordperch_playground/reader/wide/book_facts.dart';
import 'package:wordperch_playground/reader/wide/book_series.dart';
import 'package:wordperch_playground/reader/wide/chats.dart';
import 'package:wordperch_playground/reader/wide/home_beside.dart';
import 'package:wordperch_playground/reader/wide/opening.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _upright = Size(834, 1194), _lying = Size(1194, 834);
const _desk = Size(1440, 900);

Map<String, Object?> _home() {
  Map<String, Object?> book(int id, int percent) => {
    'id': '$id',
    'title': 'Tide $id',
    'author': 'Mae Linden',
    'library': 'Books',
    'progressPercent': percent,
    'coverPath': '/x',
    'coverState': 'none',
    'words': 50000,
  };
  return {
    'featured': book(1, 40),
    'reading': [book(1, 40), book(2, 60), book(3, 5)],
    'books': [for (var id = 1; id <= 12; id++) book(id, 0)],
    'shelves': <Object>[],
  };
}

Map<String, Object?> _volume(int id, {int? words}) => {
  ...FrontServer.book(id, words: words),
  'number': id,
};

Map<String, Object?> _detail() => {
  'canRead': true,
  'book': _volume(2, words: 105000),
  'about': {'summary': 'A boat comes home.'},
  'series': {
    'id': 'The Harbour',
    'name': 'The Harbour',
    'number': 2,
    'books': [_volume(1), _volume(2, words: 2500), _volume(3)],
  },
  'sections': <Object>[],
  'notes': <Object>[],
  'contents': <Object>[],
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, letters) in const [
    (_upright, 1.0),
    (_lying, 1.0),
    (_lying, 1.9),
    (_desk, 1.0),
  ]) {
    testWidgets(
      'Home shows each open book once at $window, $letters',
      (tester) => PhoneTour.run(
        tester,
        screen: window,
        textScale: letters,
        replies: {
          '*': FrontServer(
            FrontServer.shelf(12),
            home: _home(),
            minutes: const [0, 0, 0, 0, 0, 0, 0],
          ).call,
        },
        (tour) async {
          await tour.settle(20);
          final wide = window != _upright && letters == 1;
          expect(find.byType(HomeBeside), wide ? findsOneWidget : findsNothing);
          for (final name in ['Tide 2', 'Tide 3']) {
            final shown = find.descendant(
              of: find.byType(CoverPress),
              matching: find.text(name),
            );
            expect(shown, findsOneWidget, reason: name);
            if (!wide) continue;
            final hero = tester.getRect(find.byType(WideOpening));
            expect(hero.contains(tester.getCenter(shown)), isTrue);
          }
        },
      ),
    );
  }

  for (final window in const [_upright, _lying, _desk]) {
    testWidgets(
      'a series is a list with one reading time for the book at $window',
      (tester) => PhoneTour.run(
        tester,
        screen: window,
        replies: {
          '*': FrontServer([_volume(1), _volume(2), _volume(3)]).call,
          'books/2/detail': _detail(),
        },
        (tour) async {
          await tour.visit(['library']);
          await tour.settle(20);
          final cover = find.byWidgetPredicate(
            (widget) => widget is CoverPress && widget.book.id == '2',
          );
          await tester.tap(cover.hitTestable().first);
          await tour.settle(40);
          final list = find.byType(BookSeries);
          expect(list, findsOneWidget);
          for (final number in ['1', '2', '3']) {
            expect(
              find.descendant(of: list, matching: find.text(number)),
              findsOneWidget,
            );
          }
          final length = find.descendant(
            of: list,
            matching: find.textContaining(RegExp(r'\d+ (h|min)')),
          );
          expect(length, findsOneWidget);
          final said = tester.widget<Text>(length).data!;
          expect(find.text(said).evaluate().length, greaterThan(1));
          if (window == _upright) return;
          expect(
            find.descendant(
              of: find.byType(FactColumn),
              matching: find.text(said),
            ),
            findsOneWidget,
          );
        },
      ),
    );
  }

  for (final window in const [_lying, _desk]) {
    testWidgets(
      'the chats stay beside the open one at $window',
      variant: const TargetPlatformVariant({TargetPlatform.linux}),
      (tester) => PhoneTour.run(tester, screen: window, (tour) async {
        await tour.visit(['chats']);
        await tour.settle(40);
        Finder line(int at) => find
            .descendant(
              of: find.byType(WideChats),
              matching: find.byType(ChatActions),
            )
            .at(at);
        String chosen() => [
          for (final one in tester.widgetList<Semantics>(
            find.ancestor(
              of: find.descendant(
                of: find.byType(WideChats),
                matching: find.byType(ChatActions),
              ),
              matching: find.byType(Semantics),
            ),
          ))
            if (one.properties.selected ?? false)
              tester
                  .widget<ChatActions>(
                    find.descendant(
                      of: find.byWidget(one),
                      matching: find.byType(ChatActions),
                    ),
                  )
                  .chat
                  .id,
        ].single;
        String name(int at) => tester.widget<ChatActions>(line(at)).chat.id;

        final first = chosen();
        final other = name(0) == first ? 1 : 0;
        await tester.tap(line(other));
        await tour.settle(40);
        expect(chosen(), name(other));
        expect(
          tester.getRect(line(other)).right,
          lessThanOrEqualTo(
            tester.getRect(find.byType(Composer).hitTestable()).left,
          ),
        );

        await tester.tap(line(1), buttons: kSecondaryMouseButton);
        await tour.settle();
        expect(find.text('Rename'), findsOneWidget);
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tour.settle();
        expect(find.text('Rename'), findsNothing);

        await tester.tap(line(0));
        await tour.settle(40);
        await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await tour.settle(2);
        await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        await tour.settle(40);
        expect(chosen(), name(1));
      }),
    );
  }

  testWidgets(
    'an upright tablet keeps the chats on a page of their own',
    (tester) => PhoneTour.run(tester, screen: _upright, (tour) async {
      await tour.visit(['chats']);
      await tour.settle(40);
      expect(find.byType(WideChats), findsNothing);
    }),
  );

  testWidgets(
    'the Notebook list starts with all highlights and notes',
    (tester) => PhoneTour.run(tester, screen: _desk, (tour) async {
      await tour.visit(['notebook']);
      await tour.settle(40);
      final names = [
        for (final one in tester.widgetList<ListLine>(find.byType(ListLine)))
          one.name,
      ];
      expect(names.first, 'All highlights and notes');
    }),
  );
}
