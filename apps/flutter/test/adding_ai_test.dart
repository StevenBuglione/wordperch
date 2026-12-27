import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_models.dart';
import 'package:wordperch_playground/domain/arrival.dart';
import 'package:wordperch_playground/reader/adding/ai_offer.dart';
import 'package:wordperch_playground/reader/adding/batch.dart';

import 'support/adding_door.dart';
import 'support/adding_visit.dart';
import 'support/phone_tour.dart';

const _ask = 'Let AI look for this book?';
const _yes = 'Let it look', _no = 'No, thanks';
const _unknown = BookLookup(BookIdentity.unknown);
const _who = BookQuestion('q2', QuestionAbout.author, [
  BookChoice('c1', 'Jo Park', books: 1),
  BookChoice('c2', 'Lena Park', books: 2),
]);

AddingStandIn _door({BookQuestion? question}) => AddingStandIn(
  mayLookUp: true,
  landings: {
    for (final name in ['quay.epub', 'hours.epub', 'tide.epub'])
      name: Landing(
        lookup: question == null ? _unknown : null,
        question: question,
        offersAi: true,
      ),
  },
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [Size(402, 874), Size(1440, 900)]) {
    testWidgets('a book nobody knows offers AI once, at ${screen.width}', (
      tester,
    ) async {
      final door = _door();
      await visitAdding(tester, door, screen: screen, (visit) async {
        await visit.pick(['quay.epub']);
        await visit.pick(['hours.epub']);
        expect(find.text(_ask), findsOneWidget);
        expect(find.textContaining('Your own AI account'), findsOneWidget);
        expect(find.textContaining('never the book’s text'), findsOneWidget);
        expect(door.said.where((said) => said.startsWith('ai ')), isEmpty);
        await visit.tour.tap(_yes);
        expect(door.said, contains('ai true'));
        expect(find.byType(AiOffer), findsNothing);
        expect(find.textContaining('AI is looking.'), findsOneWidget);
        await visit.pick(['tide.epub']);
        expect(find.byType(AiOffer), findsNothing);
      });
    });
  }

  testWidgets('a no takes the offer away and says where to change it', (
    tester,
  ) async {
    final door = _door();
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['quay.epub']);
      await visit.tour.tap(_no);
      expect(door.said, contains('ai false'));
      expect(find.byType(AiOffer), findsNothing);
      expect(find.textContaining('AI & voice'), findsOneWidget);
    });
  });

  testWidgets('an unclear match offers AI below its question', (tester) async {
    await visitAdding(tester, _door(question: _who), (visit) async {
      await visit.pick(['quay.epub']);
      expect(find.text('Someone else'), findsOneWidget);
      expect(
        tester.getTopLeft(find.text(_ask)).dy,
        greaterThan(tester.getBottomLeft(find.text('Someone else')).dy),
      );
    });
  });

  testWidgets('several books get one offer, on their card and their page', (
    tester,
  ) async {
    final door = _door();
    await visitAdding(tester, door, (visit) async {
      await visit.pick(['quay.epub', 'hours.epub', 'tide.epub']);
      expect(find.text('Let AI look for these books?'), findsOneWidget);
      await tester.tap(find.byType(BatchCard));
      await visit.tour.settle(24);
      final offer = find.descendant(
        of: find.byType(BatchPage),
        matching: find.text(_yes),
      );
      await tester.tap(offer);
      await visit.tour.settle();
      expect(door.said, contains('ai true'));
      expect(find.byType(AiOffer), findsNothing);
    });
  });

  testWidgets('the book\u2019s details offer it too', (tester) async {
    await visitAdding(tester, _door(), (visit) async {
      await visit.pick(['quay.epub']);
      await visit.tour.tap('More');
      await visit.tour.tap('Book details');
      await visit.tour.settle(24);
      expect(find.text('Enter it myself'), findsNothing);
      expect(find.text(_ask), findsWidgets);
    });
  });

  testWidgets('one switch beside the other AI choices turns it on and off', (
    tester,
  ) async {
    await visitAdding(tester, _door(), (visit) async {
      final tour = visit.tour, reader = visit.reader;
      Future<bool?> agreed() async {
        final now = await ReadingModels(tour.api, reader).read();
        return now.settings.lookForBooks;
      }

      await tour.visit(['settings']);
      await tour.tap('AI & voice');
      expect(await agreed(), isNull);
      for (final on in [true, false]) {
        await tour.tap('Look for books I add');
        expect(await agreed(), on);
      }
    });
  });
}
