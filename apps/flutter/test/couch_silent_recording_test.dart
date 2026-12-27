import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/plays_here.dart';
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/front/couch/hero.dart';
import 'package:wordperch_playground/reader/front/couch/reading_lane.dart';

import 'support/couch.dart';

Json _book(int id, String title, {int percent = 0, Json? recording}) => {
  'id': '$id',
  'title': title,
  'author': 'Arden Vale',
  'library': 'Stories',
  'progressPercent': percent,
  'percent': percent,
  'status': percent > 0 ? 'reading' : 'unread',
  'coverPath': '',
  'recording': ?recording,
};

Json _recording({required bool playable, String? format}) => {
  'id': 'a',
  'alone': true,
  'playable': playable,
  'latest': true,
  'format': ?format,
  'narrator': 'N. Reader',
  'lengthMs': 7200000,
  'leftMs': 6900000,
  'percent': 4,
};

Map<String, Object> _replies(Json first, {List<Json>? others}) {
  final books = [
    first,
    ...others ??
        [
          for (final (i, title) in const [
            'The Lamp',
            'Over the Marsh',
            'A Winter Atlas',
            'Nine Doors',
            'The Kiln',
            'Low Tide',
          ].indexed)
            _book(i + 2, title),
        ],
  ];
  return {
    'display/home': {
      'readerName': 'Reader',
      'notes': <Object>[],
      'canRead': true,
      'reading': [first],
      'books': books,
      'featured': first,
    },
  };
}

void main() {
  String large(WidgetTester tester) =>
      tester.widget<CouchHeroPage>(find.byType(CouchHeroPage)).book.title;
  Finder card(String title) => find.byWidgetPredicate(
    (one) => one is ReadingCard && one.book.title == title,
  );
  Finder on(String title, String said) =>
      find.descendant(of: card(title), matching: find.text(said));

  for (final (name, recording) in [
    ('its files can’t be read', _recording(playable: false)),
    ('its format is unknown', _recording(playable: true, format: 'ogg')),
  ]) {
    testWidgets('the large book of Home is the next one when $name', (
      tester,
    ) async {
      addTearDown(() => unheardFormats.value = const {});
      unheardFormats.value = {'ogg'};
      await Couch.app(
        tester,
        (couch) async {
          expect(large(tester), 'The Lamp');
          expect(on('Ropes at Night', 'Can’t play'), findsOneWidget);
          expect(on('The Lamp', 'Can’t play'), findsNothing);
          await couch.press(Remote.arrowDown);
          await couch.press(Remote.arrowLeft, 3);
          expect(couch.focused, contains('Can’t play'));
          await couch.press(Remote.select);
          await couch.settle();
          expect(find.byType(CouchBook), findsOneWidget);
        },
        replies: _replies(
          _book(1, 'Ropes at Night', percent: 4, recording: recording),
        ),
      );
    });
  }

  testWidgets('a library with nothing to open still has a large book', (
    tester,
  ) async {
    await Couch.app(
      tester,
      (couch) async {
        expect(large(tester), 'Ropes at Night');
        expect(find.textContaining('can’t be played'), findsWidgets);
      },
      replies: _replies(
        _book(
          1,
          'Ropes at Night',
          percent: 4,
          recording: _recording(playable: false),
        ),
        others: const [],
      ),
    );
  });

  testWidgets('the large audiobook says its time once', (tester) async {
    await Couch.app(
      tester,
      (couch) async {
        expect(large(tester), 'Ropes at Night');
        final hero = find.byType(CouchHeroPage);
        Finder within(String said) =>
            find.descendant(of: hero, matching: find.textContaining(said));
        expect(within('1h 55m'), findsOneWidget);
        expect(within('left'), findsNothing);
        expect(within('Read by N. Reader'), findsOneWidget);
      },
      replies: _replies(
        _book(
          1,
          'Ropes at Night',
          percent: 4,
          recording: _recording(playable: true),
        ),
      ),
    );
  });
}
