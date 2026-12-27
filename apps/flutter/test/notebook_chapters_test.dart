import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/notebook/stage.dart';
import 'package:wordperch_playground/reader/notebook/thread.dart';

import 'support/phone_tour.dart';

const _long = 'In which the Keeper of the Lower Lamp Forgets What He Was Told';

Map<String, Object> _card(String id, String title, {int? chapter}) => {
  'id': id,
  'title': 'About $id',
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

Map<String, Object> _line(String id, {int? chapter}) => {
  'id': id,
  'kind': 'passage',
  'text': 'A line from $id.',
  'fields': {'chapter': ?chapter},
  'sources': [
    {'kind': 'passage', 'book': 'test', 'href': 'one', 'start': 0, 'end': 9},
  ],
  'author': 'reader',
  'revision': 1,
};

Map<String, Object> _scrap(String id, {int? chapter, String? title}) => {
  'id': id,
  'kind': 'highlight',
  'quote': 'Scrap $id',
  'text': '',
  'chapter': ?chapter,
  'chapterTitle': ?title,
  'createdAt': 1795000000000,
};

Map<String, Object> _replies() {
  final pages = [_card('gate', _long, chapter: 7), _card('part', 'Part Two')];
  return {
    'me/notebook': {
      'recent': pages,
      'books': [
        {
          'book': 'test',
          'title': 'The River Gate',
          'pages': 2,
          'notes': 3,
          'updatedAt': 1795000000000,
        },
      ],
    },
    'me/notebook/books/test': {
      'book': 'test',
      'title': 'The River Gate',
      'pages': pages,
      'pageCount': 2,
      'questions': [
        {
          'page': 'part',
          'title': 'About part',
          'block': 'q',
          'text': 'Who has the key?',
        },
      ],
      'scraps': [
        _scrap('a', title: 'Part Two'),
        _scrap('b', chapter: 7, title: _long),
        _scrap('c'),
      ],
      'scrapCount': 3,
    },
    'me/notebook/pages/gate': {
      'page': pages.first,
      'blocks': [_line('gate', chapter: 7), _line('tern'), _line('bare')],
      'links': <Object>[],
      'linkedFrom': <Object>[],
      'chapterTitles': [
        {'block': 'gate', 'title': _long},
        {'block': 'tern', 'title': 'Part Two'},
      ],
    },
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Finder said(Finder within, Pattern words) => find.descendant(
    of: within,
    matching: find.textContaining(words, findRichText: true),
  );

  void whole(WidgetTester tester, Finder within, Pattern words) {
    final found = said(within, words);
    expect(found, findsWidgets);
    for (final text in found.evaluate()) {
      final paragraph = text.findRenderObject()! as RenderParagraph;
      expect(paragraph.didExceedMaxLines, isFalse);
    }
  }

  for (final scale in [1.0, 3.12]) {
    Future<void> open(
      WidgetTester tester,
      Future<void> Function(PhoneTour tour, NotebookStage stage) then,
    ) => PhoneTour.run(
      tester,
      screen: const Size(390, 2000),
      textScale: scale,
      replies: _replies(),
      (tour) async {
        await tour.visit(['notebook']);
        await tour.settle(20);
        await then(
          tour,
          tester.widget<NotebookStage>(find.byType(NotebookStage)),
        );
      },
    );

    testWidgets('a page and its lines say the names of their chapters at '
        '$scale', (tester) async {
      await open(tester, (tour, stage) async {
        if (scale == 1) {
          expect(
            said(find.byType(NotebookStage), 'Chapter 7, $_long'),
            findsWidgets,
          );
        }
        final part = RegExp('(^|, )Part Two');
        for (
          var pull = 0;
          pull < 10 &&
              said(find.byType(NotebookStage), part).evaluate().isEmpty;
          pull++
        ) {
          await tester.dragFrom(const Offset(195, 1200), const Offset(0, -400));
          await tour.settle(4);
        }
        whole(tester, find.byType(NotebookStage), part);
        tour.start(openNotePage(tour.context, stage.doors, id: 'gate'));
        await tour.settle(20);
        final page = find.byType(NotePageView);
        whole(tester, page, 'Chapter 7, $_long');
        if (scale == 1) {
          expect(said(page, 'Chapter 7, $_long'), findsNWidgets(2));
          whole(tester, page, 'Part Two');
        }
      });
    });
  }

  testWidgets('notes of a book are gathered under the name of their chapter', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      screen: const Size(390, 2400),
      replies: _replies(),
      (tour) async {
        await tour.visit(['notebook']);
        await tour.settle(20);
        await tour.tap('The River Gate, journal');
        await tour.settle(20);
        final labels = [
          for (final line in tester.widgetList<ThreadLine>(
            find.byType(ThreadLine),
          ))
            ?line.item.over,
        ];
        expect(labels, [
          'Part Two',
          'Chapter 7, $_long',
          'Not tied to a chapter',
        ]);
        whole(tester, find.byType(ThreadLine), 'Chapter 7, $_long');
      },
    );
  });
}
