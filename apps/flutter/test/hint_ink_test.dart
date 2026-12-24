import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/reader/annotation_editor.dart';

import 'support/hint_ink.dart';
import 'support/phone_tour.dart';

const _screen = Size(402, 874);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final look in ['DARK', 'PAPER']) {
    testWidgets('Hints name each part of a note in $look', (tester) async {
      await PhoneTour.run(tester, screen: _screen, appearance: look, (
        tour,
      ) async {
        final draft = Annotation.fromJson(const {
          'id': 'draft',
          'bookId': 'test',
          'quote': 'The gate stood open.',
          'body': '',
          'href': 'chapter-1',
          'start': 0,
          'end': 10,
          'chapter': 1,
          'title': 'The River Gate',
        });
        await tour.show(AnnotationEditor(tour.session.notes, draft: draft));
        Finder says(String words) => find.byWidgetPredicate(
          (w) => w is RichText && w.text.toPlainText() == words,
        );
        expect(says('Write a thought or add a #tag'), findsOneWidget);
        expect(await checkHints(tour, 'Note'), 1);

        await tour.tap('Reflection');
        expect(says('What stood out?'), findsOneWidget);
        expect(says('Why does it matter?'), findsOneWidget);
        expect(says('Write a thought or add a #tag'), findsNothing);
        expect(await checkHints(tour, 'Reflection'), 2);

        await tour.tap('Note');
        expect(says('Write a thought or add a #tag'), findsOneWidget);
        expect(says('Why does it matter?'), findsNothing);
      });
    });
  }
}
