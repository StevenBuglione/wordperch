import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/reader/wide/book.dart';

import 'queue_fixture.dart';
import 'support/phone_tour.dart';

class _NoFiles implements BookFiles {
  @override
  Future<String?> read(String name) async => null;
  @override
  Future<void> put(String name, String value) async {}
  @override
  Future<void> remove(String name) async {}
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, scale) in const [
    (Size(834, 1194), 1.0),
    (Size(1194, 834), 1.0),
    (Size(1194, 834), 1.9),
    (Size(1440, 900), 1.0),
  ]) {
    testWidgets(
      'a borrowed book says from whom and until when at $window, $scale',
      (tester) =>
          PhoneTour.run(tester, screen: window, textScale: scale, (tour) async {
            final line = find.descendant(
              of: find.byType(WideBook),
              matching: find.textContaining('Borrowed from Robin until '),
            );
            await tour.visit(['book', tour.book.id]);
            await tour.settle(20);
            expect(find.byType(WideBook), findsOneWidget);
            expect(line, findsNothing);
            await tour.visit(['home']);
            await tour.settle(20);
            tour.library.books.first['loan'] = {
              'id': 'loan',
              'lender': 'Robin',
              'dueAt': 1798675200,
              'canRenew': true,
            };
            await tour.visit(['book', tour.book.id]);
            await tour.settle(20);
            expect(line, findsOneWidget);
          }),
    );
  }

  for (final window in const [
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
  ]) {
    testWidgets(
      'keeping a book on this device is a row like any other at $window',
      (tester) => PhoneTour.run(tester, screen: window, (tour) async {
        tour.session.downloads = Downloads(
          SavedBooks(
            MemoryStore()..data['notes.lastReader'] = 'ann',
            _NoFiles(),
            'ann',
          ),
          tour.api,
          'ann',
          allowed: true,
        );
        await tour.visit(['book', tour.book.id]);
        await tour.settle(20);
        expect(
          find.descendant(
            of: find.byType(WideBook),
            matching: find.byType(PhoneToggle),
          ),
          findsOneWidget,
        );
      }),
    );
  }

  for (final (window, name) in const [
    (Size(1194, 834), 'The Long and Winding History of the River Gate'),
    (Size(1440, 900), 'The Long and Winding History of the River Gate'),
    (Size(1440, 900), 'Tide'),
  ]) {
    testWidgets('“$name” is heard before its author at $window', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      await PhoneTour.run(tester, screen: window, (tour) async {
        final book = tour.library.books.first..['title'] = name;
        await tour.visit(['book', book['id'] as String]);
        await tour.settle(20);
        final heard = [
          for (final said in tester.semantics.simulatedAccessibilityTraversal())
            said.label,
        ];
        final author = heard.indexWhere((said) => said.startsWith('By '));
        expect(author, isPositive, reason: '$heard');
        expect(heard.indexOf(name), inExclusiveRange(-1, author));
      });
      semantics.dispose();
    });
  }
}
