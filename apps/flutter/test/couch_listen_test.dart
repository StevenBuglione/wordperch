import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/front/couch/here_time.dart';
import 'package:wordperch_playground/reader/front/couch/ways.dart';

import 'support/couch.dart';

Map<String, Object> _book({int? wordsLeft}) => {
  'id': '1',
  'title': 'Salt Roads',
  'author': 'Arden Vale',
  'library': 'Stories',
  'progressPercent': 41,
  'percent': 41,
  'status': 'reading',
  'coverPath': '',
  'wordsLeft': ?wordsLeft,
};

Map<String, Object> _replies(Map<String, Object> book) => {
  'display/home': {
    'readerName': 'Reader',
    'notes': <Object>[],
    'canRead': true,
    'reading': [book],
    'books': [book],
    'featured': book,
  },
  'display/books/1/detail': {
    'book': book,
    'canRead': true,
    'sections': <Object>[],
    'enrichments': <Object>[],
    'notes': <Object>[],
  },
};

Finder _onButton(String words) => find.descendant(
  of: find.descendant(
    of: find.byType(CouchWays),
    matching: find.byType(HereLine),
  ),
  matching: find.text(words),
);

final _bar = find.descendant(
  of: find.descendant(
    of: find.byType(CouchWays),
    matching: find.byType(HereLine),
  ),
  matching: find.byType(FractionallySizedBox),
);

void main() {
  testWidgets('a started book says Listen beside its bar without a time', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      expect(couch.focused, 'Listen');
      expect(_bar, findsOneWidget);
      expect(_onButton('Listen'), findsOneWidget);

      await couch.along(Remote.arrowRight, 'About this book', most: 3);
      await couch.press(Remote.select);
      await couch.settle(40);
      expect(find.byType(CouchBook), findsOneWidget);
      expect(_bar, findsOneWidget);
      expect(_onButton('Listen'), findsOneWidget);
    }, replies: _replies(_book()));
  });

  testWidgets('a started book with a known time shows the time instead', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      expect(couch.focused, startsWith('Listen, '));
      expect(_bar, findsOneWidget);
      expect(_onButton('Listen'), findsNothing);
    }, replies: _replies(_book(wordsLeft: 30000)));
  });
}
