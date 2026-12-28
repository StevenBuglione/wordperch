import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/broken_words.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _largest = 3.12;
const _toAct = {
  'A new shelf': ['Description (optional)', 'Sort by', 'Your order'],
  'A new smart shelf': [
    'Description (optional)',
    'Read state',
    'Shortest',
    'Longest',
    'Recently added',
  ],
  'The ratings of a smart shelf': ['Loved it', 'Not rated'],
  'The authors of a smart shelf': ['Find an author', 'Author number 3'],
  'The genres of a smart shelf': ['Add a genre', 'Historical fiction'],
  'Add to a collection': ['New collection'],
  'Shelves for a book': ['New collection'],
  'Lists for a book': ['New list'],
  'Chats': ['Ask anything'],
  'A new chat': ['Ask anything'],
  'A chat': ['Ask a follow-up'],
  'A quiz': ['Write the next question'],
  'Searching notes': ['Search notes', 'All books', 'All types'],
  'Linking to a page': ['Find a page or name a new one'],
  'Highlights': ['All books', '3 highlights in 3 books'],
  'How your notes are kept': ['Kept for you', 'Questions'],
  'Two versions of a note': [
    'This note changed elsewhere. Choose which version to keep.',
  ],
  'Finished book': ['How was it? Only you see this.'],
  'End of a chapter in Focus': ['Continue', 'Look back', 'Done'],
};

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  testWidgets('Chats without an AI account shows how to connect one', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        await phonePages.firstWhere((page) => page.name == 'Chats').open(tour);
        expect(find.text('Connect an AI account'), findsOneWidget);
        expect(
          brokenWords(tester, upTo: 99).where((said) => said.contains('AI')),
          isEmpty,
        );
      },
      screen: const Size(402, 874),
      textScale: _largest,
      replies: const {
        'GET me/ai/models': {
          'accounts': <Object>[],
          'defaults': <String, Object>{},
          'favorites': <Object>[],
          'recent': <Object>[],
        },
      },
    );
  });

  for (final MapEntry(key: name, value: wanted) in _toAct.entries) {
    testWidgets('$name shows what a reader needs to act', (tester) async {
      final page = phonePages.firstWhere((page) => page.name == name);
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          final broken = <String>{}, seen = <String>{};
          void look() {
            broken.addAll(brokenWords(tester, upTo: 99));
            seen.addAll([
              for (final words in wanted)
                if (find.text(words, findRichText: true).evaluate().isNotEmpty)
                  words,
            ]);
          }

          look();
          final position = PageMeasure(tester).position;
          while (position != null &&
              position.maxScrollExtent.isFinite &&
              position.pixels < position.maxScrollExtent) {
            position.jumpTo(
              math.min(position.pixels + 620, position.maxScrollExtent),
            );
            await tour.settle(3);
            look();
          }
          expect(seen, containsAll(wanted));
          final words = {for (final all in wanted) ...all.split(' ')};
          expect(
            broken.where((said) {
              final quoted = said.substring(1, said.indexOf('"', 1));
              return said.contains('is cut off')
                  ? wanted.contains(quoted)
                  : words.contains(quoted);
            }),
            isEmpty,
          );
        },
        screen: const Size(402, 874),
        textScale: _largest,
        state: page.state,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
      );
    });
  }
}
