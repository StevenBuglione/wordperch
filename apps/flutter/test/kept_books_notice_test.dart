import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/reader/download_controls.dart';

import 'queue_fixture.dart';
import 'support/phone_tour.dart';
import 'support/two_readers.dart';

const _line =
    'Some downloads were removed. Download them again to keep them here.';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [Size(402, 874), Size(1440, 900)]) {
    for (final unnamed in [true, false]) {
      testWidgets(
        'Saved books ${unnamed ? 'says once that downloads went' : 'says nothing when nothing went'} at $screen',
        (tester) => PhoneTour.run(tester, screen: screen, (tour) async {
          final store = MemoryStore();
          store.data.addAll({
            'notes.lastReader': 'ann',
            'saved.placesListed': '1',
            if (unnamed)
              'saved.books': jsonEncode([
                {
                  'bookId': 'harbor',
                  'title': 'The Harbor',
                  'editionId': 'new',
                  'savedAt': 1,
                  'bytes': 1,
                },
              ]),
          });
          final books = SavedBooks(store, ShelfFiles(), 'ann');
          await books.connect();
          final api = tour.session.api;
          Future<void> look() async {
            await tour.show(
              SavedSettings(
                Downloads(books, api, 'ann', allowed: true),
                key: UniqueKey(),
              ),
            );
            await tour.settle(10);
          }

          await look();
          expect(
            find.textContaining(_line),
            unnamed ? findsOneWidget : findsNothing,
          );
          expect(find.textContaining('The Harbor'), findsNothing);
          await look();
          expect(find.textContaining(_line).hitTestable(), findsNothing);
        }),
      );
    }
  }
}
