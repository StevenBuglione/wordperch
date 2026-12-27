import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/reader/loan_actions.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';
import 'package:wordperch_playground/ui/menu_hold.dart';
import 'package:wordperch_playground/ui/menu_look.dart';
import 'package:wordperch_playground/ui/menu_mark.dart';

import 'queue_fixture.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _screens = [
  {'id': 'sample-tv', 'name': 'Studio TV'},
];
const _on = {
  'deviceId': 'sample-tv',
  'device': 'Studio TV',
  'live': true,
  'mode': 'home',
};
const _loans = {
  'enabled': true,
  'lent': <Object>[],
  'candidates': [
    {'id': 'kim', 'name': 'Kim'},
  ],
};
const _lent = {
  'enabled': true,
  'lent': [
    {'id': 'a', 'borrower': 'Kim with a very long name', 'dueAt': 1798675200},
    {'id': 'b', 'borrower': 'Sam', 'dueAt': 1798675200},
  ],
  'candidates': <Object>[],
};

class _Later {
  final _answer = Completer<http.Response>();
  Future<http.Response> call() => _answer.future;
  void say(Object reply, [int status = 200]) => _answer.complete(
    http.Response(
      jsonEncode(reply),
      status,
      headers: {'content-type': 'application/json'},
    ),
  );
}

class _Files implements BookFiles {
  final _contents = <String, String>{};
  @override
  Future<String?> read(String name) async => _contents[name];
  @override
  Future<void> put(String name, String value) async => _contents[name] = value;
  @override
  Future<void> remove(String name) async => _contents.remove(name);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Finder row(String label) => find.ancestor(
    of: find.descendant(of: find.byType(MenuHold), matching: find.text(label)),
    matching: find.byWidgetPredicate(
      (w) => w is ConstrainedBox && w.constraints.minHeight == MenuLook.row,
    ),
  );

  Rect place(WidgetTester tester, String label) =>
      tester.getRect(row(label).first);

  ({double mark, double words, double height}) shape(
    WidgetTester tester,
    String label,
  ) => (
    mark: tester
        .getCenter(
          find
              .descendant(of: row(label).first, matching: find.byType(MenuMark))
              .first,
        )
        .dx,
    words: tester.getTopLeft(find.text(label).last).dx,
    height: place(tester, label).height,
  );

  bool picks(WidgetTester tester, String label) => find
      .ancestor(of: find.text(label).last, matching: find.byType(MenuChoice))
      .evaluate()
      .isNotEmpty;

  Future<void> open(
    WidgetTester tester,
    Map<String, Object> replies,
    Future<void> Function(PhoneTour tour) look, {
    double textScale = 1,
    String language = 'en',
    String button = 'Book actions',
  }) {
    tester.platformDispatcher.localesTestValue = [Locale(language)];
    addTearDown(tester.platformDispatcher.clearLocalesTestValue);
    return PhoneTour.run(
      tester,
      (tour) async {
        tour.session.downloads = Downloads(
          SavedBooks(
            MemoryStore()..data['notes.lastReader'] = 'ann',
            _Files(),
            'ann',
          ),
          tour.api,
          'ann',
          allowed: true,
        );
        await tour.visit(['book', 'test']);
        await tour.tap(button);
        await look(tour);
      },
      screen: _phone,
      textScale: textScale,
      replies: replies,
    );
  }

  const answered = {
    'GET books/test/loans': _loans,
    'GET devices': _screens,
    'GET devices/sample-tv/now': _on,
    'POST devices/sample-tv/commands': <String, Object>{},
  };

  testWidgets('every row of a book menu has one shape and Start over is last', (
    tester,
  ) async {
    await open(tester, answered, (tour) async {
      final first = shape(tester, 'Read next');
      const labels = [
        'Read next',
        'Add',
        'Your rating',
        'Read on Studio TV',
        'Lend',
        'Keep on this device',
        'Mark as finished',
        'Privacy',
        'Book details',
        'Report a book issue',
        'Start over',
      ];
      for (final label in labels) {
        expect(row(label), findsWidgets, reason: label);
        final now = shape(tester, label);
        expect(now.mark, moreOrLessEquals(first.mark, epsilon: .01));
        expect(now.words, moreOrLessEquals(first.words, epsilon: .01));
        expect(now.height, MenuLook.row, reason: label);
        expect(picks(tester, label), isTrue, reason: label);
      }
      for (final (above, below) in [
        for (var i = 1; i < labels.length; i++) (labels[i - 1], labels[i]),
      ]) {
        expect(
          place(tester, below).top - place(tester, above).bottom,
          below == 'Mark as finished' || below == 'Start over'
              ? MenuLook.gap
              : 0,
          reason: '$above, $below',
        );
      }
    });
  });

  testWidgets('a book menu has its rows before the server answers', (
    tester,
  ) async {
    final marks = _Later();
    await open(tester, {...answered, 'GET me/books/test/marks': marks.call}, (
      tour,
    ) async {
      expect(find.byType(CircularProgressIndicator), findsNothing);
      final before = place(tester, 'Mark as finished');
      expect(picks(tester, 'Mark as finished'), isTrue);
      marks.say({'finished': true, 'next': true});
      await tour.settle();
      expect(place(tester, 'Mark as not finished'), before);
      await tester.tapAt(const Offset(40, 700));
      await tour.settle();
      await tester.tap(
        find.bySemanticsLabel('Book actions').hitTestable().first,
      );
      for (var i = 0; i < 8; i++) {
        await tester.pump(const Duration(milliseconds: 8));
        expect(find.byType(CircularProgressIndicator), findsNothing);
        expect(find.text('Mark as finished'), findsNothing);
      }
      expect(find.text('Mark as not finished'), findsOneWidget);
      await tour.settle();
    });
  });

  for (final (name, scale) in [('usual', 1.0), ('large', 1.6)]) {
    testWidgets('late answers light their rows up in place, $name text', (
      tester,
    ) async {
      final loans = _Later(), now = _Later();
      await open(
        tester,
        {
          'GET books/test/loans': loans.call,
          'GET devices': _screens,
          'GET devices/sample-tv/now': now.call,
          'POST devices/sample-tv/commands': <String, Object>{},
        },
        textScale: scale,
        (tour) async {
          const still = ['Add', 'Mark as finished', 'Start over'];
          final before = [for (final label in still) place(tester, label)];
          expect(picks(tester, 'Lend'), isFalse);
          expect(picks(tester, 'Read on Studio TV'), isFalse);
          await tester.tap(find.text('Lend'), warnIfMissed: false);
          await tour.settle();
          expect(find.byType(LoanSheet), findsNothing);
          expect(find.byType(MenuHold), findsOneWidget);
          loans.say(_lent);
          now.say(_on);
          await tour.settle();
          expect([for (final label in still) place(tester, label)], before);
          expect(picks(tester, 'Read on Studio TV'), isTrue);
          expect(
            picks(tester, 'Lent to Kim with a very long name, Sam'),
            isTrue,
          );
          await tour.tap('Read on Studio TV');
          expect(find.byType(MenuHold), findsNothing);
        },
      );
    });
  }

  testWidgets('a screen that turns out to be off keeps its place, dimmed', (
    tester,
  ) async {
    final now = _Later();
    await open(tester, {...answered, 'GET devices/sample-tv/now': now.call}, (
      tour,
    ) async {
      final before = place(tester, 'Start over');
      now.say({..._on, 'live': false});
      await tour.settle();
      expect(place(tester, 'Start over'), before);
      expect(picks(tester, 'Read on Studio TV'), isFalse);
      await tester.tapAt(const Offset(30, 800));
      await tour.settle();
      await tour.tap('Book actions');
      expect(find.text('Read on Studio TV'), findsNothing);
    });
  });

  testWidgets('a screen nobody knew of waits for the next opening', (
    tester,
  ) async {
    final screens = _Later();
    await open(tester, {...answered, 'GET devices': screens.call}, (
      tour,
    ) async {
      final before = place(tester, 'Start over');
      screens.say(_screens);
      await tour.settle();
      expect(place(tester, 'Start over'), before);
      expect(find.text('Read on Studio TV'), findsNothing);
      await tester.tapAt(const Offset(30, 800));
      await tour.settle();
      await tour.tap('Book actions');
      expect(picks(tester, 'Read on Studio TV'), isTrue);
    });
  });

  testWidgets('sliding to a row that used to stand apart picks it', (
    tester,
  ) async {
    await open(tester, answered, (tour) async {
      final finger = await tester.startGesture(
        tester.getCenter(find.text('Your rating')),
      );
      await tester.pump(const Duration(milliseconds: 60));
      await finger.moveTo(tester.getCenter(find.text('Lend')));
      await tester.pump(const Duration(milliseconds: 60));
      await finger.moveTo(tester.getCenter(find.text('Read on Studio TV')));
      await tester.pump(const Duration(milliseconds: 60));
      await finger.up();
      await tour.settle();
      expect(find.byType(RemoteScreen), findsOneWidget);
    });
  });

  testWidgets('the row that keeps a book says each state in one place', (
    tester,
  ) async {
    final edition = _Later();
    await open(tester, {...answered, 'POST books/test/prepare': edition.call}, (
      tour,
    ) async {
      final before = place(tester, 'Start over');
      await tester.tap(find.text('Keep on this device'));
      await tour.settle(2);
      expect(find.text('Saving… 0%'), findsOneWidget);
      expect(picks(tester, 'Saving… 0%'), isFalse);
      expect(place(tester, 'Start over'), before);
      edition.say({'code': 'unavailable'}, 503);
      await tour.settle();
      expect(find.textContaining("It couldn't be saved"), findsOneWidget);
      expect(picks(tester, 'Keep on this device'), isTrue);
      expect(place(tester, 'Start over'), before);
    });
  });

  testWidgets('a kept book can be removed from the same row', (tester) async {
    await open(tester, answered, (tour) async {
      final before = place(tester, 'Start over');
      await tester.tap(find.text('Keep on this device'));
      await tour.settle(30);
      expect(picks(tester, 'Remove download'), isTrue);
      expect(place(tester, 'Start over'), before);
      await tester.tap(find.text('Remove download'));
      await tour.settle();
      expect(picks(tester, 'Keep on this device'), isTrue);
      expect(place(tester, 'Start over'), before);
    });
  });

  testWidgets('the late rows speak Spanish', (tester) async {
    await open(
      tester,
      {...answered, 'GET books/test/loans': _lent},
      language: 'es',
      button: 'Acciones del libro',
      (tour) async {
        expect(find.text('Leer en Studio TV'), findsOneWidget);
        expect(find.textContaining('Prestado a Kim'), findsOneWidget);
        expect(find.text('Guardar en este dispositivo'), findsOneWidget);
      },
    );
  });
}
