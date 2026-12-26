import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_models.dart';
import 'package:wordperch_playground/reader/settings/phone_ai.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _first = 'WordPerch wrote this from what you highlighted';
const _today = 'That’s enough new notes for today.';
const _plan = 'There’s little left of your AI plan';

Map<String, Object> _home({String? resting, bool? first}) => {
  'GET me/notebook': {
    'recent': const <Json>[
      {
        'id': 'gate',
        'title': 'The second key',
        'kind': 'idea',
        'book': 'test',
        'revision': 1,
        'updatedAt': 1700005200000,
        'preview': 'Who has it?',
      },
    ],
    'books': const <Json>[],
    if (first != null)
      'worthKnowing': {
        'text': 'Who has the second key?',
        'change': 'tidy',
        'page': 'gate',
        'first': first,
      },
    'resting': ?resting,
  },
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> notes(
    WidgetTester tester,
    Map<String, Object> replies,
    Future<void> Function(PhoneTour tour) look,
  ) => PhoneTour.run(tester, screen: _phone, replies: replies, (tour) async {
    await tour.visit(['notebook']);
    await tour.settle(20);
    await look(tour);
  });

  testWidgets('the first notes say who wrote them and lead to the switch', (
    tester,
  ) async {
    await notes(tester, _home(first: true), (tour) async {
      expect(find.textContaining(_first), findsOneWidget);
      await tour.tapStarting(_first);
      expect(find.byType(PhoneAiPage), findsOneWidget);
      expect(find.text('Keep my notes for me'), findsOneWidget);
    });
  });

  testWidgets('later notes and other reasons add no line', (tester) async {
    await notes(tester, _home(first: false), (_) async {
      expect(find.text('Who has the second key?'), findsOneWidget);
      for (final line in [_first, _today, _plan]) {
        expect(find.textContaining(line), findsNothing);
      }
    });
  });

  for (final (reason, line) in [('daily', _today), ('plan', _plan)]) {
    testWidgets('notes that rest say so: $reason', (tester) async {
      await notes(tester, _home(resting: reason), (_) async {
        expect(find.textContaining(line), findsOneWidget);
      });
    });
  }

  testWidgets('one tap turns the notes off, the next one on again', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _phone, (tour) async {
      Future<bool> kept() async {
        final reader = tour.session.reader.id;
        final now = await ReadingModels(tour.api, reader).read();
        return now.settings.keepNotes;
      }

      await tour.visit(['settings']);
      await tour.tap('AI & voice');
      expect(await kept(), isTrue);
      await tour.tap('Keep my notes for me');
      expect(await kept(), isFalse);
      await tour.tap('Keep my notes for me');
      expect(await kept(), isTrue);
    });
  });

  testWidgets('questions about chapters are on until they are turned off, and '
      'leave with the notes', (tester) async {
    await PhoneTour.run(tester, screen: _phone, (tour) async {
      Future<bool?> asks() async {
        final reader = tour.session.reader.id;
        final now = await ReadingModels(tour.api, reader).read();
        return now.settings.askAboutChapters;
      }

      const name = 'Ask me about a chapter';
      await tour.visit(['settings']);
      await tour.tap('AI & voice');
      expect(await asks(), isNull);
      await tour.tap(name);
      expect(await asks(), isFalse);
      await tour.tap(name);
      expect(await asks(), isTrue);
      await tour.tap('Keep my notes for me');
      expect(find.text(name), findsNothing);
    });
  });
}
