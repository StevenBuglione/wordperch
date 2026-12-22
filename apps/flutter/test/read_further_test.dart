import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/reader/chat/read_further.dart';

import 'reader_ui_test.dart' show fixture;

http.Response ok(Object value) => http.Response(
  jsonEncode(value),
  200,
  headers: {'content-type': 'application/json'},
);

void main() {
  for (final behind in [true, false]) {
    testWidgets('A book chat offers to count unread pages: $behind', (t) async {
      final counted = <String>[];
      final api = fixture(
        intercept: (r) async {
          if (r.url.path.endsWith('/read-to-place')) {
            counted.add(r.url.path);
            return ok({'href': 'c', 'offset': 9, 'done': false});
          }
          return r.url.path.endsWith('/xray')
              ? ok({
                  'upTo': 16,
                  'scope': 'book',
                  'entries': <Object>[],
                  'behind': behind,
                })
              : null;
        },
      );
      final told = <bool>[];
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: ReadFurther(
              Conversations(api, 'r'),
              'dune',
              changed: told.add,
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      final offer = find.text('I’ve read up to my place');
      expect(offer, behind ? findsOneWidget : findsNothing);
      expect(told, [behind]);
      if (!behind) return;
      await t.tap(offer);
      await t.pumpAndSettle();
      expect(counted.single, endsWith('/books/dune/read-to-place'));
      expect(offer, findsNothing);
      expect(told, [true, false]);
    });
  }
}
