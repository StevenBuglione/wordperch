import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/book_parts.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/notes/suggestion_preview.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';

import 'support/phone_tour.dart';

const _sections = <Json>[
  {'href': 'cover'},
  {'href': 'c1', 'title': 'The Tern', 'chapter': 1},
  {'href': 'c1b'},
  {'href': 'c2', 'chapter': 2},
  {'href': 'c3', 'title': 'Chapter 3', 'chapter': 3},
];

Json _note(int? chapter) => {
  'quote': 'She counted the ropes.',
  'body': '',
  'chapter': chapter,
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('A part has its chapter’s name, never its file’s number', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      final words = tour.context.words;
      final parts = BookParts(_sections, const []);
      expect(
        [
          for (final part in parts.rows(words, [
            'cover',
            'c1',
            'c1b',
            'c2',
            'c3',
            'new',
          ]))
            part.name,
        ],
        [
          'Opening pages',
          'Chapter 1, The Tern',
          'Chapter 1, The Tern, continued',
          'Chapter 2',
          'Chapter 3',
          'Chapter 3, continued',
        ],
      );
    });
  });

  testWidgets('Chapters that begin inside a file each get their own row', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      final words = tour.context.words;
      final parts = BookParts(
        [
          {'href': 'a', 'chapter': 1},
          {'href': 'b', 'chapter': 2},
        ],
        [
          {'title': 'The Tern', 'href': 'a', 'offset': 90},
          {'title': 'Part Two', 'href': 'a', 'offset': 400},
          {'title': 'The Bell', 'href': 'a', 'offset': 400},
          {'title': 'Low Water', 'href': 'b', 'offset': 300},
        ],
      );
      expect(parts.rows(words, ['a', 'b']), [
        (name: 'Opening pages', href: 'a', from: 0, to: 90),
        (name: 'The Tern', href: 'a', from: 90, to: 400),
        (name: 'The Bell', href: 'a', from: 400, to: null),
        (name: 'The Bell, continued', href: 'b', from: 0, to: 300),
        (name: 'Low Water', href: 'b', from: 300, to: null),
      ]);
      expect(parts.chapter(words, 1, {'href': 'a', 'start': 500}), 'The Bell');
      expect(parts.chapter(words, 1), 'Chapter 1');
      expect(parts.chapter(words, 9), 'Chapter 9');
    });
  });

  testWidgets('A note suggestion names both chapters', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      final item = <String, dynamic>{
        'kind': 'file',
        'reason': 'It is about the harbour.',
        'note': _note(1),
        'after': _note(2),
        'value': '2',
      };
      await tour.show(
        Material(
          child: Center(
            child: SuggestionPreview(
              item,
              parts: BookParts(_sections, const []),
              accept: () {},
              skip: () {},
            ),
          ),
        ),
      );
      expect(find.text('Chapter 1, The Tern  →  Chapter 2'), findsOneWidget);
    });
  });

  testWidgets(
    'The strip above the tabs names the chapter and keeps its share',
    (tester) async {
      const name = 'The Keeper Who Would Not Leave the Lamp Room at Night';
      await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
        final book = await tour.session.catalog.book('test');
        tour.session.rememberReading(
          ReadingSpot(
            book,
            ReadingWay.page,
            12,
            41,
            here: true,
            chapterTitle: name,
          ),
        );
        await tour.settle(20);
        final strip = find.byType(ResumeStrip);
        final named = find.descendant(
          of: strip,
          matching: find.text('Chapter 12, $name'),
        );
        final share = find.descendant(of: strip, matching: find.text(' · 41%'));
        expect(named, findsOneWidget);
        final read = tester.renderObject<RenderParagraph>(
          find.descendant(of: share, matching: find.byType(RichText)),
        );
        expect(read.didExceedMaxLines, isFalse);
        expect(tester.getRect(named).right, tester.getRect(share).left);
      });
    },
  );
}
