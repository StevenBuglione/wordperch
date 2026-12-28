import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/collections/arrange.dart';
import 'package:wordperch_playground/reader/collections/membership.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

Map<String, Object?> _shelf(String id, String name, {bool holds = false}) => {
  'id': id,
  'name': name,
  'kind': 'collection',
  'mine': true,
  'holds': holds,
};

class _Server {
  final sent = <(String, Object?)>[];
  final mine = [
    _shelf('a', 'Beach', holds: true),
    _shelf('b', 'Winter'),
    _shelf('c', 'Classics'),
  ];

  Object _keep(String way, Object? Function() answer) =>
      (http.BaseRequest request) {
        final body = (request as http.Request).body;
        sent.add((way, body.isEmpty ? null : jsonDecode(body)));
        return http.Response(jsonEncode(answer()), 200);
      };

  Map<String, Object> get replies => {
    'me/shelves': (http.BaseRequest _) =>
        http.Response(jsonEncode({'mine': mine, 'shared': <Object>[]}), 200),
    'POST me/shelves': _keep('new', () {
      mine.add(_shelf('d', 'Trains'));
      return mine.last;
    }),
    'PUT me/shelves/order': _keep('order', () => <String, Object>{}),
    for (final id in ['a', 'b', 'c', 'd'])
      'POST me/shelves/$id/books': _keep(id, () {
        final shelf = mine.firstWhere((one) => one['id'] == id);
        shelf['holds'] = shelf['holds'] != true;
        return shelf;
      }),
  };
}

Finder _handle(String name) =>
    find.byWidgetPredicate((w) => w is Press && w.name == name);

void main() {
  for (final (window, screen) in const [
    ('a phone', Size(402, 874)),
    ('a wide window', Size(1440, 900)),
  ]) {
    void check(String what, Future<void> Function(PhoneTour, _Server) body) {
      final server = _Server();
      testWidgets(
        '$what in $window',
        (tester) => PhoneTour.run(
          tester,
          (tour) => body(tour, server),
          screen: screen,
          replies: server.replies,
        ),
      );
    }

    List<String> checked() => [
      for (final row in find.byType(PhoneRow).evaluate())
        if ((row.widget as PhoneRow).selected ?? false)
          (row.widget as PhoneRow).title,
    ];
    List<String> listed() => [
      for (final row in find.byType(PhoneRow).evaluate())
        (row.widget as PhoneRow).title,
    ];

    check('a book joins and leaves a collection', (tour, server) async {
      await tour.show(Membership(tour.session, 'test', lists: false));
      expect(find.byType(CheckboxListTile), findsNothing);
      expect(checked(), ['Beach']);
      await tour.tap('Winter');
      await tour.settle(20);
      expect(checked(), ['Beach', 'Winter']);
      await tour.tap('Beach');
      await tour.settle(20);
      expect(checked(), ['Winter']);
      expect(server.sent.map((one) => one.$1), ['b', 'a']);
      expect((server.sent.first.$2! as Map)['add'], ['test']);
      expect((server.sent.last.$2! as Map)['remove'], ['test']);
    });

    check('a new collection takes the book at once', (tour, server) async {
      await tour.show(Membership(tour.session, 'test', lists: false));
      expect(tour.labels, isNot(contains('Add')));
      await tour.tester.enterText(find.byType(TextFormField), 'Trains');
      await tour.settle(3);
      await tour.tap('Add');
      await tour.settle(20);
      expect(checked(), ['Beach', 'Trains']);
      expect(server.sent.map((one) => one.$1), ['new', 'd']);
      expect(tour.labels, isNot(contains('Add')));
    });

    check('collections are put in order by hand', (tour, server) async {
      await tour.show(Arrange(tour.session));
      expect(listed(), ['Beach', 'Winter', 'Classics']);
      final from = tour.tester.getCenter(_handle('Move Beach'));
      final to = tour.tester.getCenter(_handle('Move Classics'));
      final hand = await tour.tester.startGesture(from);
      for (var i = 1; i <= 8; i++) {
        await hand.moveTo(Offset.lerp(from, to + const Offset(0, 10), i / 8)!);
        await tour.tester.pump(const Duration(milliseconds: 50));
      }
      await hand.up();
      await tour.settle(20);
      expect(listed(), ['Winter', 'Classics', 'Beach']);
      expect(server.sent.single.$1, 'order');
      expect(jsonEncode(server.sent.single.$2), contains('["b","c","a"]'));
    });

    check('a book leaves Up next from its row', (tour, _) async {
      final shelf = await Catalog(tour.session.api).page();
      for (final book in shelf.books.take(2)) {
        await tour.session.browse.change(book.id, 'next', true);
      }
      await tour.show(Arrange(tour.session, upNext: true));
      final before = listed();
      expect(before, hasLength(2));
      await tour.tap('Remove ${before.first}');
      await tour.settle(20);
      expect(listed(), before.sublist(1));
      expect(_handle('Move ${before.last}'), findsNothing);
    });

    check('the handle also moves without dragging', (tour, server) async {
      await tour.show(Arrange(tour.session));
      await tour.tap('Move Classics');
      await tour.settle(10);
      expect(tour.labels, isNot(contains('Move down')));
      await tour.tap('Move up');
      await tour.settle(20);
      expect(listed(), ['Beach', 'Classics', 'Winter']);
      expect(jsonEncode(server.sent.single.$2), contains('["a","c","b"]'));
    });
  }
}
