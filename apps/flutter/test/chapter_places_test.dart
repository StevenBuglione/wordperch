import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/drop_split.dart';
import 'package:wordperch_playground/reader/book_parts.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/listening/spoken_book.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/notes/suggestion_preview.dart';
import 'package:wordperch_playground/reader/now_playing.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';

import 'support/phone_tour.dart';

const _sections = <Json>[
  {'href': 'cover'},
  {'href': 'c1', 'title': 'The Tern', 'chapter': 1},
  {'href': 'c1b'},
  {'href': 'c2', 'chapter': 2, 'opening': 'Nobody rang the bell…'},
  {'href': 'c3', 'title': 'Chapter 3', 'chapter': 3},
];

Json _note(int? chapter) => {
  'quote': 'She counted the ropes.',
  'body': '',
  'chapter': chapter,
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a list of parts never numbers a cover or a second file', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      final words = tour.context.words;
      expect(BookParts.named(words, _sections), [
        'Opening pages',
        'The Tern',
        'The Tern, continued',
        '“Nobody rang the bell…”',
        'Chapter 3',
      ]);
      expect(
        BookParts.named(words, const [
          {'href': 'one'},
          {'href': 'two', 'title': 'The Oar'},
        ]),
        ['Opening pages', 'The Oar'],
      );
      expect(
        BookParts.named(words, const [
          {'href': 'cover', 'picture': true},
          {'href': 'one', 'opening': 'The tide was out'},
          {'href': 'two', 'chapter': 1, 'opening': 'Seven ropes'},
          {'href': 'blank'},
        ]),
        [
          'Picture',
          '“The tide was out”',
          '“Seven ropes”',
          '“Seven ropes”, continued',
        ],
      );
      expect(
        BookParts.named(words, const [
          {'href': 'one', 'chapter': 1},
          {'href': 'two', 'chapter': 2},
        ]),
        ['1 of 2', '2 of 2'],
        reason: 'a copy saved before the server told how sections begin',
      );
    });
  });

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
          'The Tern',
          'The Tern, continued',
          '“Nobody rang the bell…”',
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
      expect(parts.chapter(words, 1), 'Passage');
      expect(parts.chapter(words, 9), 'Chapter 9');
      final printed = BookParts(
        const [
          {'href': 'a', 'chapter': 1},
          {'href': 'b', 'chapter': 2},
        ],
        const [
          {'title': 'Chapter 7. The Bell', 'href': 'a', 'offset': 0},
          {'title': 'Chapter 8. The Rope', 'href': 'a', 'offset': 400},
          {'title': 'Chapter 9. The Tide', 'href': 'b', 'offset': 90},
        ],
      );
      expect(
        printed.chapter(words, 8, {'href': 'b', 'start': 40}),
        'Chapter 8. The Rope',
      );
      expect(printed.chapter(words, 9), 'Chapter 9. The Tide');
      expect(printed.chapter(words, 2), 'Chapter 2');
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
      expect(find.text('The Tern  →  “Nobody rang the bell…”'), findsOneWidget);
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
          matching: find.textContaining('The Keeper Who'),
        );
        final share = find.descendant(of: strip, matching: find.text(' · 41%'));
        expect(named, findsOneWidget);
        final said = tester.widget<Text>(named).data!;
        expect(said, endsWith('…'));
        expect(name, startsWith('${said.replaceAll('…', '')} '));
        final read = tester.renderObject<RenderParagraph>(
          find.descendant(of: share, matching: find.byType(RichText)),
        );
        expect(read.didExceedMaxLines, isFalse);
        expect(tester.getRect(named).right, tester.getRect(share).left);
      });
    },
  );

  testWidgets('The lock screen says the chapter’s name', (tester) async {
    final titles = <Object?>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      NowPlaying.channel,
      (call) async {
        if (call.method == 'show') titles.add((call.arguments as Map)['title']);
        return null;
      },
    );
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      final home = CornerRoom.of(
        tester.element(find.byType(ViewButton)),
      ).view.center;
      await tester.tapAt(home);
      await tour.settle(40);
      await tester.tapAt(DropSplit.middle(home, 1, 1));
      await tour.settle(80);
      final view = tester.widget<ListeningControls>(
        find.byType(ListeningControls).first,
      );
      view.player.toggle();
      await tour.settle(40);
      expect(titles, isNotEmpty);
      expect(
        titles.last,
        chapterLine(tour.context.words, (view.player as SpokenBook).r),
      );
      view.player.pause();
    });
  }, variant: TargetPlatformVariant.only(TargetPlatform.iOS));
}
