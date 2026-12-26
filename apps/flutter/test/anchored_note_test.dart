import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/couch/book_notes.dart';
import 'package:wordperch_playground/reader/couch/note_page.dart';
import 'package:wordperch_playground/reader/couch/notes.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/note_list.dart';
import 'package:wordperch_playground/reader/notes/detail.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';

const _label = {
  'en': 'Anchored to another edition',
  'es': 'Anclada a otra edición',
};

void _whole(WidgetTester tester, Finder labels, double edge) {
  expect(labels, findsWidgets);
  for (final one in labels.evaluate()) {
    final drawn = one.renderObject! as RenderParagraph;
    expect(drawn.didExceedMaxLines, isFalse, reason: 'cut short');
    final place = drawn.localToGlobal(Offset.zero) & drawn.size;
    expect(place.left, greaterThanOrEqualTo(0));
    expect(place.right, lessThanOrEqualTo(edge));
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [Size(375, 667), Size(402, 874)]) {
    for (final MapEntry(key: language, value: label) in _label.entries) {
      for (final scale in const [1.0, 1.3, 2.0, 3.0]) {
        testWidgets(
          'the whole label shows at ${screen.width.round()} wide, '
          '${scale}x, in $language',
          (tester) => PhoneTour.run(
            tester,
            screen: screen,
            textScale: scale,
            state: 'edition',
            (tour) async {
              await tour.visit(['notebook']);
              await tour.tap('All highlights and notes');
              StyleScope.of(
                tour.context,
              )!.change((style) => style.setLanguage(language));
              await tour.settle();
              Finder labels(Finder place) => find.descendant(
                of: place,
                matching: find.descendant(
                  of: find.text(label),
                  matching: find.byType(RichText),
                ),
              );
              final list = find.byType(NoteList);
              await tester.scrollUntilVisible(
                find.text('Who rebuilt the bridge?'),
                120,
                scrollable: find
                    .descendant(of: list, matching: find.byType(Scrollable))
                    .first,
              );
              await tour.settle();
              _whole(tester, labels(list), screen.width);
              await tour.tap('Who rebuilt the bridge?');
              _whole(tester, labels(find.byType(NoteDetail)), screen.width);
            },
          ),
        );
      }
    }
  }

  testWidgets('a TV says it too, in the list and on the note', (tester) async {
    await Couch.app(tester, state: 'edition', (couch) async {
      await couch.menu('Notebook');
      final session = tester
          .state<CouchNotesState>(find.byType(CouchNotes))
          .widget
          .session;
      openBookNotes(
        tester.element(find.byType(CouchNotes)),
        session,
        CatalogBook.fromJson(const {
          'id': 'test',
          'title': 'The River Gate',
          'library': 'Library',
        }),
        visit: (_, _, _) {},
      ).ignore();
      await couch.settle(20);
      for (
        var i = 0;
        i < 20 && !couch.focused.contains('Who rebuilt the bridge?');
        i++
      ) {
        await couch.press(Remote.arrowDown);
      }
      expect(couch.focused, contains(_label['en']));
      final listed = find.descendant(
        of: find.textContaining(_label['en']!),
        matching: find.byType(RichText),
      );
      _whole(tester, listed, 1920);
      await couch.press(Remote.select);
      await couch.settle();
      _whole(
        tester,
        find.descendant(of: find.byType(CouchNotePage), matching: listed),
        1920,
      );
      expect(find.text('Open in book'), findsNothing);
    });
  });
}
