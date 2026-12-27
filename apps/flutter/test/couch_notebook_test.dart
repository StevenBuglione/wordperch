import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/couch/book_notes.dart';
import 'package:wordperch_playground/reader/couch/cards.dart';
import 'package:wordperch_playground/reader/couch/jacket.dart';
import 'package:wordperch_playground/reader/couch/notebook_page.dart';
import 'package:wordperch_playground/reader/couch/notes.dart';
import 'package:wordperch_playground/reader/couch/page_changes.dart';
import 'package:wordperch_playground/reader/couch/picture.dart';
import 'package:wordperch_playground/reader/front/couch/lit.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/tv/book.dart';
import 'package:wordperch_playground/studio/sample_pages.dart';

import 'support/couch.dart';
import 'support/whole_words.dart';

final _asked = <String>[];

http.Response? _watch(http.BaseRequest asked) {
  _asked.add('${asked.method} ${asked.url.path}');
  return null;
}

Iterable<String> get _writes => _asked.where(
  (asked) => asked.contains('notebook') && !asked.startsWith('GET'),
);

LibrarySession _session(WidgetTester tester) => tester
    .state<CouchNotesState>(find.byType(CouchNotes, skipOffstage: false))
    .widget
    .session;

Future<void> _open(Couch couch, String page) async {
  await couch.menu('Notebook');
  await couch.along(Remote.arrowUp, 'Recent pages', most: 6);
  await couch.press(Remote.arrowRight);
  for (var i = 0; i < 20 && !couch.focused.startsWith(page); i++) {
    await couch.press(Remote.arrowDown);
  }
  expect(couch.focused, startsWith(page));
  await couch.press(Remote.select);
  await couch.settle();
  expect(find.byType(CouchNotebookPage), findsOneWidget);
}

void _legible(WidgetTester tester, Finder within) {
  final all = find.descendant(of: within, matching: find.byType(RichText));
  final drawn = find
      .descendant(of: find.byType(PlainCover), matching: find.byType(RichText))
      .evaluate()
      .toSet();
  for (final element in all.evaluate()) {
    if (drawn.contains(element)) continue;
    final span = (element.widget as RichText).text;
    final style = span.style;
    final words = span.toPlainText();
    if (words.trim().isEmpty || (style?.fontFamily ?? '').contains('Icon')) {
      continue;
    }
    final box = element.renderObject! as RenderBox;
    final scale = box.getTransformTo(null).entry(0, 0) * 2;
    final scaler = (element.widget as RichText).textScaler;
    expect(
      WholeWords.smallest(span, scaler, 14) * scale,
      greaterThanOrEqualTo(23.9),
      reason: '"$words"',
    );
  }
}

Map<String, Object> _named() {
  Map<String, Object> card(String id, String title, {int? chapter}) => {
    'id': id,
    'title': 'About $title',
    'kind': 'idea',
    'book': 'test',
    'chapter': ?chapter,
    'chapterTitle': title,
    'layout': 'plain',
    'author': 'reader',
    'revision': 1,
    'preview': '',
    'createdAt': 1795000000000,
    'updatedAt': 1795000000000,
  };
  Map<String, Object> line(String id, {int? chapter}) => {
    'id': id,
    'kind': 'passage',
    'text': 'A line from $id.',
    'fields': {'chapter': ?chapter},
    'sources': <Object>[],
    'author': 'reader',
    'revision': 1,
  };
  final pages = [
    card('gate', 'The Oiled Gate', chapter: 7),
    card('between', 'Interlude'),
  ];
  return {
    'display/me/notebook': {'recent': pages, 'books': <Object>[]},
    'display/me/notebook/pages/gate': {
      'page': pages.first,
      'blocks': [line('gate', chapter: 7), line('tern'), line('bare')],
      'links': <Object>[],
      'linkedFrom': <Object>[],
      'chapterTitles': [
        {'block': 'gate', 'title': 'The Oiled Gate'},
        {'block': 'tern', 'title': 'Interlude'},
      ],
    },
  };
}

void main() {
  setUp(_asked.clear);

  testWidgets('cards, a page and its lines say the names of their chapters', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Notebook');
      await couch.settle();
      expect(find.textContaining('Chapter 7, The Oiled Gate'), findsOneWidget);
      expect(find.textContaining(RegExp('^(.*  ·  )?Interlude')), findsWidgets);
      await _open(couch, 'About The Oiled Gate');
      final page = find.byType(CouchNotebookPage);
      Finder said(Pattern words) =>
          find.descendant(of: page, matching: find.textContaining(words));
      expect(said('Chapter 7, The Oiled Gate'), findsNWidgets(2));
      expect(said('Interlude'), findsOneWidget);
      _legible(tester, page);
    }, replies: _named());
  });

  testWidgets('a page opens whole, its lines lead on, and Back returns', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _open(couch, 'Why Mara trusts the map');
      expect(couch.focused, 'What changed');
      _legible(tester, find.byType(CouchNotebookPage));
      expect(find.text('Delete page'), findsNothing);
      await couch.press(Remote.arrowDown);
      expect(couch.focused, contains('Mara traced the tide lines'));
      for (var i = 0; i < 12 && !couch.lit.contains('Mara'); i++) {
        await couch.press(Remote.arrowDown);
        _legible(tester, find.byType(CouchNotebookPage));
      }
      await couch.walk('To the person', [Remote.select], most: 1);
      expect(
        find.text(
          'The mapmaker’s daughter. She counts tides the way '
          'other people count money.',
          findRichText: true,
        ),
        findsOneWidget,
      );
      await couch.back();
      expect(couch.focused, 'Mara');
      await couch.press(Remote.arrowUp, 12);
      expect(couch.focused, 'What changed');
      await couch.back();
      expect(couch.focused, startsWith('Why Mara trusts the map'));
      expect(_writes, isEmpty);
    }, replies: {'*': _watch});
  });

  testWidgets('a link to another book is read here and removed elsewhere', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _open(couch, 'Tides as a clock');
      for (var i = 0; i < 16 && !couch.lit.contains('Open the note'); i++) {
        await couch.press(Remote.arrowDown);
        _legible(tester, find.byType(CouchNotebookPage));
      }
      expect(couch.focused, 'Open the note');
      expect(
        find.text('In a narrow bay the water has nowhere to go but up.'),
        findsOneWidget,
      );
      expect(find.text('Remove'), findsNothing);
      await couch.press(Remote.select);
      await couch.settle();
      expect(
        tester
            .widget<CouchNotebookPage>(find.byType(CouchNotebookPage).last)
            .line,
        'bay-0',
      );
      expect(find.byKey(const ValueKey('sought')), findsOneWidget);
      expect(_writes, isEmpty);
    }, replies: {'*': _watch});
  });

  testWidgets('a line from the book opens the book there', (tester) async {
    await Couch.app(tester, (couch) async {
      await _open(couch, 'Why Mara trusts the map');
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.select);
      await couch.settle(30);
      final page = tester.widget<ReadingPage>(find.byType(ReadingPage));
      final session = tester.widget<TvBook>(find.byType(TvBook)).r;
      expect(page.citation!.anchor, endsWith('#${session.citedRange!.start}'));
      expect(session.citedRange!.start, greaterThan(0));
      expect(
        find.text(const ReaderStrings('en').tvReaderCitationChanged),
        findsNothing,
      );
    });
  });

  testWidgets('a line written on the phone arrives whole and is shown', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _open(couch, 'Why Mara trusts the map');
      const line = 'I wrote this on the sofa, on my phone, about the ferry.';
      SamplePages.latest!.lines('trust');
      SamplePages.latest!.reply(
        'PATCH',
        'me/notebook/pages/trust',
        {
          'operationId': 'phone',
          'revision': 1,
          'operations': [
            {
              'type': 'insert',
              'block': {'id': 'new', 'kind': 'paragraph', 'text': line},
            },
          ],
        },
        const {},
        const [],
      );
      expect(find.text(line, findRichText: true), findsNothing);
      await _session(tester).pages.undo('elsewhere', page: 'trust');
      await couch.settle(20);
      expect(find.text(line, findRichText: true), findsOneWidget);
      expect(
        tester.getRect(find.text(line, findRichText: true)).bottom,
        lessThan(540),
      );
    });
  });

  testWidgets('a change is undone after a question, and none deletes a page', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _open(couch, 'Why Mara trusts the map');
      SamplePages.latest!.write('trust', [
        {
          'type': 'insert',
          'block': {'id': 'said', 'kind': 'paragraph', 'text': 'Said aloud.'},
        },
      ]);
      await couch.press(Remote.select);
      expect(find.byType(CouchPageChanges), findsOneWidget);
      _legible(tester, find.byType(CouchPageChanges));
      expect(couch.lit, [startsWith('Added what you said')]);
      expect(find.text('You started this page'), findsOneWidget);
      await couch.press(Remote.select);
      expect(couch.focused, 'Leave it as it is');
      await couch.press(Remote.select);
      expect(_writes, isEmpty);
      await couch.press(Remote.select);
      await couch.walk('Undo', [Remote.arrowUp, Remote.select], most: 2);
      await couch.settle(20);
      expect(_writes, hasLength(1));
      expect(
        _writes.single,
        matches(r'^POST .*/pages/trust/changes/talk-\d+/undo$'),
      );
      expect(
        SamplePages.latest!.lines('trust').any((b) => b['id'] == 'said'),
        isFalse,
      );
      await couch.press(Remote.arrowDown);
      expect(couch.lit, isEmpty);
      expect(find.text('You started this page'), findsOneWidget);
    }, replies: {'*': _watch});
  });

  testWidgets('a finished book has its own page, with what mattered', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _open(couch, 'A World of Tides');
      expect(find.text('What you made of it'), findsOneWidget);
      await couch.press(Remote.arrowDown);
      expect(couch.focused, contains('The sea keeps time better'));
      for (final title in [
        'Who and what mattered',
        'What you wondered',
        'Where you changed your mind',
      ]) {
        for (var i = 0; i < 12 && find.text(title).evaluate().isEmpty; i++) {
          await couch.press(Remote.arrowDown);
        }
        expect(find.text(title), findsOneWidget);
        _legible(tester, find.byType(CouchNotebookPage));
      }
    });
  });

  testWidgets('a page with 500 lines is read a screen at a time', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _open(couch, 'Everything about tides');
      for (var i = 0; i < 20; i++) {
        await couch.press(Remote.arrowDown);
        expect(couch.lit.length, lessThanOrEqualTo(1));
      }
      expect(find.text('Part 1'), findsNothing);
    });
  });

  testWidgets('a book shows its pages, then its highlights and notes', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Notebook');
      for (
        var i = 0;
        i < 9 && !couch.focused.startsWith('The River Gate');
        i++
      ) {
        await couch.press(Remote.arrowDown);
      }
      expect(couch.focused, startsWith('The River Gate'));
      await couch.settle();
      expect(find.text('People'), findsOneWidget);
      expect(find.text('Chapter 1'), findsWidgets);
      _legible(tester, find.byType(CouchNotes));
      await couch.press(Remote.arrowRight);
      expect(couch.focused, startsWith('The ferryman'));
    });
  });

  testWidgets('the notes of one book open from anywhere', (tester) async {
    await Couch.app(tester, (couch) async {
      await couch.menu('Notebook');
      final session = _session(tester);
      _asked.clear();
      expect(await bookHasNotes(session, 'test'), isTrue);
      expect(await bookHasNotes(session, 'v3'), isTrue);
      expect(await bookHasNotes(session, 'nothing'), isFalse);
      expect(
        _asked.where((asked) => asked.endsWith('/notebook')).length,
        lessThan(2),
      );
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
      expect(find.byType(CouchBookNotes), findsOneWidget);
      expect(couch.focused, startsWith('The ferryman'));
      _legible(tester, find.byType(CouchBookNotes));
      for (final part in [BookSky, CouchJacket]) {
        expect(
          find.descendant(
            of: find.byType(CouchBookNotes),
            matching: find.byType(part),
          ),
          findsOneWidget,
        );
      }
      await couch.back();
      expect(find.byType(CouchBookNotes), findsNothing);
    }, replies: {'*': _watch});
  });

  testWidgets('cards that are due are gone through with OK', (tester) async {
    final graded = <Object?>[];
    await Couch.app(
      tester,
      (couch) async {
        await couch.menu('Notebook');
        showPage<void>(
          tester.element(find.byType(CouchNotes)),
          CouchCards(_session(tester).notebook, [
            for (final (i, side) in [
              'What went out?\n\nThe lamp.',
              'Who rows?\n\nThe ferryman.',
            ].indexed)
              {
                'id': 'card$i',
                'bookTitle': 'The River Gate',
                'body': '$side\n\n#flashcard',
                'review': {
                  'id': 'card$i',
                  'revision': 1,
                  'streak': i,
                  'due': true,
                },
              },
          ]),
        ).ignore();
        await couch.settle();
        expect(find.text('The River Gate  ·  1 of 2'), findsOneWidget);
        expect(couch.focused, 'Show answer');
        expect(find.text('The lamp.'), findsNothing);
        _legible(tester, find.byType(CouchCards));
        await couch.press(Remote.select);
        expect(find.text('The lamp.'), findsOneWidget);
        expect(couch.focused, 'Got it  ·  1 day');
        _legible(tester, find.byType(CouchCards));
        await couch.press(Remote.select);
        await couch.settle();
        expect(couch.focused, 'Show answer');
        await couch.press(Remote.select);
        expect(couch.focused, 'Got it  ·  3 days');
        await couch.press(Remote.arrowUp);
        expect(couch.focused, 'Again  ·  10 min');
        await couch.press(Remote.select);
        await couch.settle();
        expect(graded, [true, false]);
        expect(couch.focused, 'Done');
        expect(find.text('All caught up'), findsOneWidget);
        await couch.press(Remote.select);
        await couch.settle();
        expect(find.byType(CouchCards), findsNothing);
      },
      replies: {
        '*': (http.BaseRequest asked) {
          if (!asked.url.path.endsWith('/notebook/review')) return null;
          final body = jsonDecode((asked as http.Request).body) as Map;
          graded.add(body['recalled']);
          return http.Response(
            '{}',
            200,
            headers: {'content-type': 'application/json'},
          );
        },
      },
    );
  });

  testWidgets('a picture on the TV says once what it rests on', (tester) async {
    await Couch.app(tester, (couch) async {
      await _open(couch, 'Why Mara trusts the map');
      const said =
          'Mara trusts the map. The map was her mother’s. The ferryman doubts it.';
      for (var i = 0; i < 14 && !couch.lit.contains(said); i++) {
        await couch.press(Remote.arrowDown);
      }
      expect(couch.lit, contains(said));
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.text(said).hitTestable(), findsOneWidget);
      final source = find.text('Chapter 1');
      expect(
        find.descendant(of: find.byType(CouchPicture).last, matching: source),
        findsOneWidget,
      );
      expect(source.hitTestable(), findsNothing);
      expect(find.text('Ask about this'), findsNothing);
    });
  });

  testWidgets('a page the reader can no longer open says so', (tester) async {
    await Couch.app(
      tester,
      (couch) async {
        await _open(couch, 'Why Mara trusts the map');
        expect(find.text('This page was deleted.'), findsOneWidget);
        await couch.back();
        expect(find.byType(CouchNotebookPage), findsNothing);
      },
      replies: {
        '*': (http.BaseRequest asked) => asked.url.path.endsWith('/pages/trust')
            ? http.Response(
                jsonEncode({'code': 'notebook_page_not_found'}),
                404,
                headers: {'content-type': 'application/json'},
              )
            : null,
      },
    );
  });
}
