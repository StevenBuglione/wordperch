import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/desk/stopped_page.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/couch.dart';

Future<void> _toBook(Couch couch) async {
  await couch.along(Remote.arrowRight, 'About this book', most: 3);
  await couch.press(Remote.select);
  await couch.settle(40);
}

http.Response? _place(http.BaseRequest asked) =>
    asked.method == 'GET' && asked.url.path.endsWith('/progress')
    ? http.Response(
        jsonEncode({'href': 'b', 'offset': 420, 'revision': 3}),
        200,
        headers: {'content-type': 'application/json'},
      )
    : null;

void main() {
  testWidgets('where you stopped is told a line at a time and flows on', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _toBook(couch);
      await couch.along(Remote.arrowRight, 'Where you stopped', most: 4);
      await couch.press(Remote.select);
      expect(find.byType(StoppedPage), findsOneWidget);
      expect(couch.focused, anyOf('Listen', 'Focus'));
      await couch.walk(
        'Back to the book',
        [Remote.goBack],
        most: 1,
        to: 'Where you stopped',
      );
      expect(find.byType(StoppedPage), findsNothing);
      await couch.press(Remote.select);
      await couch.settle(500);
      expect(find.byType(StoppedPage), findsNothing);
      expect(find.byType(ReadingPage), findsOneWidget);
    }, replies: {'*': _place});
  });

  testWidgets('a book without a saved place goes straight on', (tester) async {
    await Couch.app(tester, (couch) async {
      await _toBook(couch);
      await couch.along(Remote.arrowRight, 'Where you stopped', most: 4);
      await couch.press(Remote.select);
      await couch.settle(20);
      expect(find.byType(StoppedPage), findsNothing);
      expect(find.byType(ReadingPage), findsOneWidget);
    });
  });

  testWidgets('the list and the conversation are one press apart', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Chats');
      expect(find.text('Reading a map'), findsWidgets);
      await couch.along(
        Remote.arrowDown,
        'The missing bridge, The River Gate',
        most: 3,
      );
      final chat = couch.focused;
      expect(chat, startsWith('The missing bridge'));
      await couch.press(Remote.arrowRight);
      expect(couch.focused, isNot(chat));
      await couch.walk(
        'Back to the list',
        [Remote.arrowLeft],
        most: 1,
        to: chat,
      );
      await couch.press(Remote.arrowRight);
      await couch.press(Remote.arrowUp, 6);
      expect(couch.focused, isNot(endsWith('Chats')));
      await couch.walk('Back key', [Remote.goBack], most: 1, to: chat);
      await couch.walk('To the menu', [Remote.goBack], most: 1, to: 'Chats');
    });
  });

  testWidgets('without chats the page says where they come from', (
    tester,
  ) async {
    await Couch.app(
      tester,
      (couch) async {
        await couch.menu('Chats');
        expect(find.textContaining('No chats yet.'), findsOneWidget);
        await couch.press(Remote.arrowDown);
        expect(couch.focused, 'New question');
      },
      replies: {
        'display/me/ai/threads': {'threads': <Object>[]},
      },
    );
  });

  testWidgets('a note opens in one press, and nothing here can delete it', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Notebook');
      await couch.press(Remote.arrowDown);
      final book = couch.focused;
      await couch.press(Remote.arrowRight);
      final note = couch.focused;
      await couch.walk('Open', [Remote.select], most: 1, to: 'Open in book');
      expect(find.text('Delete'), findsNothing);
      expect(find.text('Speak a note'), findsNothing);
      await couch.walk('Back', [Remote.goBack], most: 1, to: note);
      await couch.walk('And back', [Remote.goBack], most: 1, to: book);
    });
  });

  testWidgets('settings are ten rows, all whole, and Back keeps the row', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Account');
      await couch.walk(
        'To Settings',
        [Remote.arrowDown, Remote.arrowDown, Remote.select],
        most: 3,
        to: 'Page color, Perch',
      );
      final seen = {couch.focused};
      for (var i = 0; i < 14; i++) {
        await couch.press(Remote.arrowDown);
        seen.add(couch.focused);
        expect(couch.place.bottom, lessThan(540 - 24));
      }
      expect(seen, hasLength(11));
      await couch.press(Remote.arrowUp, 10);
      await couch.walk(
        'Another page color',
        [Remote.select, Remote.arrowDown, Remote.select, Remote.goBack],
        most: 4,
        to: 'Page color, Mist',
      );
    });
  });

  testWidgets('disconnecting asks first and stays by default', (tester) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Account');
      await couch.press(Remote.arrowDown, 3);
      expect(couch.focused, 'Disconnect TV');
      await couch.press(Remote.select);
      expect(couch.focused, 'Stay');
    });
  });
}
