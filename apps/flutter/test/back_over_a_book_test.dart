import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

const _upright = Size(402, 874), _sideways = Size(874, 402);

Finder _named(String name) => find
    .byWidgetPredicate(
      (widget) =>
          widget is Tooltip && widget.message == name ||
          widget is Semantics && widget.properties.label == name,
    )
    .hitTestable();

class _Book {
  _Book(this.tour);
  final PhoneTour tour;
  WidgetTester get tester => tour.tester;

  static Future<void> open(
    WidgetTester tester,
    Size screen,
    Future<void> Function(_Book book) body,
  ) => PhoneTour.run(
    tester,
    screen: screen,
    settings: const {'reader.layout': 'scroll'},
    (tour) async {
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      await body(_Book(tour));
    },
  );

  Future<void> tap(String name) async {
    expect(_named(name), findsWidgets, reason: name);
    await tester.tap(_named(name).first);
    await tour.settle(24);
  }

  Future<void> focus() async {
    if (_named('Reading mode').evaluate().isEmpty) {
      await tester.tapAt(tester.getCenter(find.byType(PageBody)));
      await tour.settle(24);
    }
    if (_named('Focus').evaluate().isEmpty) await tap('Reading mode');
    await tap('Focus');
  }

  Future<void> choose() async {
    expect(_named('Listen'), findsNothing);
    await tap('Reading mode');
    expect(_named('Listen'), findsWidgets);
  }

  Future<void> select() async {
    final page = tester.getRect(find.byType(PageBody));
    await tester.longPressAt(page.center - Offset(page.width * .2, 0));
    await tour.settle(24);
    expect(selected, isTrue);
  }

  bool get selected => tester
      .stateList<EditableTextState>(find.byType(EditableText))
      .any((text) => !text.textEditingValue.selection.isCollapsed);

  Future<void> back() async {
    await tester.binding.handlePopRoute();
    await tour.settle(30);
  }

  Future<void> escape() async {
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tour.settle(30);
  }

  void isOpen() => expect(find.byType(ReadingPage), findsOneWidget);
  void isLeft() => expect(find.byType(ReadingPage), findsNothing);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (way, leave) in [
    ('Back', (_Book book) => book.back()),
    ('Escape', (_Book book) => book.escape()),
  ]) {
    testWidgets('$way closes the choice of mode in Page before the book', (
      tester,
    ) async {
      await _Book.open(tester, _upright, (book) async {
        await book.choose();
        await leave(book);
        book.isOpen();
        expect(_named('Listen'), findsNothing);
        await leave(book);
        book.isLeft();
      });
    });

    for (final (held, screen) in [
      ('upright', _upright),
      ('on its side', _sideways),
    ]) {
      testWidgets('$way closes the choice of mode in Focus, $held', (
        tester,
      ) async {
        await _Book.open(tester, screen, (book) async {
          await book.focus();
          await book.choose();
          await leave(book);
          book.isOpen();
          expect(_named('Listen'), findsNothing);
          await leave(book);
          book.isLeft();
        });
      });

      testWidgets('$way lets go of selected words first, $held', (
        tester,
      ) async {
        await _Book.open(tester, screen, (book) async {
          await book.select();
          await leave(book);
          book.isOpen();
          expect(book.selected, isFalse);
          await leave(book);
          book.isLeft();
        });
      });
    }
  }

  testWidgets('Back closes the choice again after it was opened again', (
    tester,
  ) async {
    await _Book.open(tester, _upright, (book) async {
      for (var i = 0; i < 2; i++) {
        await book.choose();
        await book.back();
        book.isOpen();
        expect(_named('Listen'), findsNothing);
      }
      await book.choose();
      await book.tap('Reading mode');
      await book.back();
      book.isLeft();
    });
  });

  for (final (action, returns) in [
    ('Highlight', false),
    ('Add note', true),
    ('Ask', true),
    ('Explain', true),
  ]) {
    testWidgets('$action keeps no selection that Back would have to end', (
      tester,
    ) async {
      await _Book.open(tester, _upright, (book) async {
        await book.select();
        if (find.text(action).evaluate().isEmpty) {
          await tester.tap(find.byTooltip('More').last);
          await book.tour.settle(12);
        }
        await tester.tap(find.text(action).last);
        await book.tour.settle(40);
        expect(book.selected, isFalse);
        if (returns) {
          await book.back();
          book.isOpen();
        }
        await book.back();
        book.isLeft();
      });
    });
  }

  testWidgets('An edge swipe on an iPhone never leaves a book', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    try {
      await _Book.open(tester, _upright, (book) async {
        for (final open in [false, true]) {
          if (open) await book.choose();
          await tester.timedDragFrom(
            const Offset(2, 430),
            const Offset(330, 0),
            const Duration(milliseconds: 220),
          );
          await book.tour.settle(30);
          book.isOpen();
        }
      });
    } finally {
      debugDefaultTargetPlatformOverride = null;
    }
  });
}
