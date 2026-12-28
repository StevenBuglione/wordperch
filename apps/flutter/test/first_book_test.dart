import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/empty_library.dart';
import 'package:wordperch_playground/reader/notebook.dart';
import 'package:wordperch_playground/reader/shelves.dart';

import 'support/phone_tour.dart';

http.Response _json(Object? body) => http.Response(
  jsonEncode(body),
  200,
  headers: {'content-type': 'application/json'},
);

class _Server {
  _Server({this.mayAdd = true});
  final bool mayAdd;
  String state = 'checking';
  int asked = 0, looks = 0;
  Completer<void> news = Completer();
  String mark = 'boot-0-0';

  void letIn() {
    state = 'added';
    mark = 'boot-1-0';
    news.complete();
  }

  Future<http.Response?> _now(http.BaseRequest request) async {
    if (request.url.queryParameters['known'] == mark) await news.future;
    return _json({
      'version': 'boot-1--',
      'devices': <Object>[],
      'changed': mark,
    });
  }

  Map<String, Object> get replies => {
    'me': _me,
    'devices/now': _now,
    'me/added-books': _books,
    'me/added-books/a1': () => _json(_item()),
  };

  http.Response _me() {
    looks++;
    return _json({
      'id': 'noor',
      'name': 'Noor',
      'role': 'reader',
      'libraryAvailable': state == 'added',
      'wordPerchAccount': true,
    });
  }

  Map<String, Object?> _item() => {
    'id': 'a1',
    'key': 'wp-abcdefgh1234-0-0',
    'name': 'lantern.epub',
    'bytes': 10,
    'received': 10,
    'state': state,
    'audience': 'private',
    'mayShare': false,
    'addedAt': 1798113600,
    if (state == 'added')
      'book': {
        'id': 'b1',
        'title': 'The Lantern Road',
        'authors': ['Mara Ellison'],
        'format': 'epub',
        'cover': false,
      },
  };

  http.Response _books() {
    asked++;
    return _json({
      'limits': {
        'bytes': 1 << 29,
        'part': 1 << 23,
        'open': 100,
        'formats': ['epub'],
      },
      'mayAdd': mayAdd,
      'startsAs': 'private',
      'items': mayAdd ? [_item()] : <Object>[],
    });
  }
}

Future<void> _seconds(WidgetTester tester, int count) async {
  for (var second = 0; second < count; second++) {
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 40)),
    );
    await tester.pump(const Duration(seconds: 1));
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a library someone else adds opens by itself', (tester) async {
    final server = _Server(mayAdd: false);
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      state: 'independent',
      replies: server.replies,
      (tour) async {
        await _seconds(tester, 3);
        expect(find.byType(EmptyLibrary), findsOneWidget);
        final looks = server.looks;
        await _seconds(tester, 10);
        expect(server.looks, looks, reason: 'it waits without asking again');
        server.letIn();
        await _seconds(tester, 2);
        await tour.settle();
        expect(find.byType(EmptyLibrary), findsNothing);
        expect(find.byType(DiscoveryView), findsOneWidget);
      },
    );
  });

  testWidgets('a page opened from there stays until it is closed', (
    tester,
  ) async {
    final server = _Server(mayAdd: false);
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      state: 'independent',
      replies: server.replies,
      (tour) async {
        await _seconds(tester, 3);
        await tester.tap(find.text('Open Notebook'));
        await tour.settle();
        server.letIn();
        await _seconds(tester, 5);
        expect(find.byType(NotebookPage), findsOneWidget);
        expect(find.byType(DiscoveryView), findsNothing);
        await tester.tap(find.bySemanticsLabel('Back').first);
        await _seconds(tester, 3);
        await tour.settle();
        expect(find.byType(DiscoveryView), findsOneWidget);
      },
    );
  });

  testWidgets('a first book opens the library by itself', (tester) async {
    final server = _Server();
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      state: 'independent',
      replies: server.replies,
      (tour) async {
        expect(find.byType(EmptyLibrary), findsOneWidget);
        expect(find.text('Add books'), findsOneWidget);
        expect(
          find.text('Your account is ready. Add books to start reading.'),
          findsOneWidget,
        );
        server.state = 'added';
        await _seconds(tester, 6);
        expect(server.asked, greaterThan(1));
        await tour.settle();
        expect(find.byType(EmptyLibrary), findsNothing);
        expect(find.byType(DiscoveryView), findsOneWidget);
      },
    );
  });

  testWidgets('without the Upload switch nothing offers it', (tester) async {
    final server = _Server(mayAdd: false);
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      state: 'independent',
      replies: server.replies,
      (tour) async {
        expect(server.asked, greaterThan(0));
        expect(find.byType(EmptyLibrary), findsOneWidget);
        server.news.complete();
        await _seconds(tester, 1);
        expect(find.text('Add books'), findsNothing);
      },
    );
  });
}
