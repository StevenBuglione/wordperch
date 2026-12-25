import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/details.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _shared = 'admin/shared-books/test';

class _Office {
  _Office({
    this.linked = true,
    this.open = true,
    this.stays = false,
    this.shared = true,
  });
  final bool linked, stays, shared;
  bool open;
  final heard = <String>[];

  Map<String, Object> get replies => {
    'GET books/test/detail': () => http.Response(
      jsonEncode({
        'book': {
          ...FrontServer.book(3, title: 'The Lantern Road'),
          'id': 'test',
        },
        'canRead': true,
        'sections': [
          {'href': 'a', 'chapter': 1, 'index': 0},
        ],
        if (linked && shared) 'shared': true,
      }),
      200,
      headers: {'content-type': 'application/json; charset=utf-8'},
    ),
    'GET me/admin': {
      'linked': linked,
      'trusted': linked,
      'open': open,
      'canLink': false,
      'canAsk': false,
      'password': true,
      'passkey': false,
      'deviceSecret': false,
    },
    'POST me/admin/open': () {
      heard.add('open');
      open = true;
      return http.Response('{}', 200);
    },
    'GET $_shared': () {
      heard.add('look');
      if (!open) return http.Response('{"code":"owner_required"}', 401);
      if (!shared) return http.Response('{"code":"book_not_found"}', 404);
      return http.Response(
        '{"title":"The Lantern Road","by":"Bea","addedAt":1,"stays":$stays}',
        200,
      );
    },
    'DELETE $_shared': () {
      heard.add('remove');
      return http.Response('', 204);
    },
  };
}

Future<void> _menu(
  WidgetTester tester,
  _Office office,
  Future<void> Function(PhoneTour tour) body,
) => PhoneTour.run(
  tester,
  (tour) async {
    await tour.visit(['book', 'test']);
    await tour.tap('Book actions');
    await tour.settle();
    await body(tour);
  },
  screen: const Size(402, 874),
  replies: office.replies,
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('an admin removes a book somebody shared, for everyone', (
    tester,
  ) async {
    final office = _Office();
    await _menu(tester, office, (tour) async {
      await tour.tap('Remove from library');
      await tour.settle();
      expect(find.text('Remove “The Lantern Road”?'), findsOneWidget);
      expect(
        find.textContaining('Bea shared it. It goes away for everyone.'),
        findsOneWidget,
      );
      expect(office.heard, isNot(contains('remove')));
      await tour.tap('Remove');
      await tour.settle();
      expect(office.heard.last, 'remove');
      expect(find.byType(BookDetails), findsNothing);
    });
  });

  testWidgets('closed administration is opened first', (tester) async {
    final office = _Office(open: false);
    await _menu(tester, office, (tour) async {
      expect(office.heard, isEmpty);
      await tour.tap('Remove from library');
      await tour.settle();
      await tester.enterText(find.byType(EditableText).last, 'sample');
      await tour.tap('Continue');
      await tour.settle();
      expect(office.heard, ['look', 'open', 'look']);
      await tour.tap('Remove');
      await tour.settle();
      expect(office.heard.last, 'remove');
      expect(find.byType(BookDetails), findsNothing);
    });
  });

  testWidgets('a book another library also has is said to stay', (
    tester,
  ) async {
    final office = _Office(stays: true);
    await _menu(tester, office, (tour) async {
      await tour.tap('Remove from library');
      await tour.settle();
      expect(find.textContaining('The book stays'), findsOneWidget);
      await tour.tap('Cancel');
      await tour.settle();
      expect(office.heard, isNot(contains('remove')));
      expect(find.byType(BookDetails), findsOneWidget);
    });
  });

  testWidgets('nobody else is offered it, nor for another book', (
    tester,
  ) async {
    for (final office in [_Office(linked: false), _Office(shared: false)]) {
      await _menu(tester, office, (tour) async {
        expect(find.text('Report a book issue'), findsOneWidget);
        expect(find.text('Remove from library'), findsNothing);
      });
    }
  });
}
