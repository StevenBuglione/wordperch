import 'dart:convert';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/front/parts.dart';

import 'support/broken_words.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

class _LikeAndroid extends TextScaler {
  const _LikeAndroid(this.chosen);
  final double chosen;
  @override
  double scale(double size) =>
      size * (size > 12 ? 1 + (chosen - 1) * .8 : chosen);
  @override
  double get textScaleFactor => chosen;
}

const _shapes = [
  (1.0, 3),
  (1.24, 3),
  (1.3, 2),
  (1.65, 2),
  (1.88, 2),
  (2.0, 1),
  (3.12, 1),
];
const _pages = {'A shelf', 'Books'};

http.Response _shelved() => http.Response(
  jsonEncode({
    'books': [
      for (final (i, (title, author)) in const [
        ('The Lantern Keepers of Harrow', 'Francesca Hodgson Bennett'),
        ('Marchwood', 'Ada Wren'),
        ('A House with Seven Doors', 'Inez Hart'),
        ('Orchard', 'Theodora Blackwood'),
      ].indexed)
        {
          'id': '${900 + i}',
          'title': title,
          'author': author,
          'library': 'Books',
          'progressPercent': 0,
          'coverState': 'none',
        },
    ],
    'libraries': ['Books'],
    'total': 4,
  }),
  200,
  headers: {'content-type': 'application/json'},
);

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  test('covers follow the size a person chose, not how one text grew', () {
    expect(CoversShown.at(TextScaler.noScaling), CoversShown.grid);
    expect(CoversShown.at(const TextScaler.linear(1.24)), CoversShown.grid);
    expect(CoversShown.at(const _LikeAndroid(1.3)), CoversShown.pairs);
    expect(CoversShown.at(const _LikeAndroid(1.6)), CoversShown.pairs);
    expect(CoversShown.at(const _LikeAndroid(2)), CoversShown.list);
  });

  for (final page in phonePages.where((one) => _pages.contains(one.name))) {
    for (final (scale, across) in _shapes) {
      testWidgets('${page.name} shows whole titles at $scale times', (
        tester,
      ) async {
        await PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            final covers = find.descendant(
              of: find.byType(CoverGrid),
              matching: find.byType(CoverPress),
            );
            final places = [
              for (final one in covers.evaluate())
                tester.getRect(find.byWidget(one.widget)),
            ];
            expect(places, isNotEmpty);
            final row = places.where(
              (one) => (one.bottom - places.first.bottom).abs() < 2,
            );
            expect(row, hasLength(across));
            expect(find.text('Search these books'), findsOneWidget);
            expect(
              tester
                  .renderObject<RenderParagraph>(
                    find.descendant(
                      of: find.text('Search these books'),
                      matching: find.byType(RichText),
                    ),
                  )
                  .didExceedMaxLines,
              isFalse,
            );
            if (across == 3) return;
            final cut = [
              ...brokenWords(tester, upTo: 14).where(
                (said) =>
                    said.contains('cut_at_word') ||
                    said.contains('cover_grid') ||
                    said.contains('book_shelf'),
              ),
              for (final said in tester.widgetList<Text>(
                find.descendant(
                  of: find.byType(CoverGrid),
                  matching: find.byType(Text),
                ),
              ))
                if (said.data?.endsWith('\u2026') ?? false) said.data!,
            ];
            expect(cut, isEmpty);
          },
          screen: const Size(402, 874),
          textScale: scale,
          state: page.state,
          path: page.path,
          layout: page.layout,
          replies: {
            ...page.replies,
            if (page.name == 'A shelf') 'books': _shelved,
          },
        );
      });
    }
  }
}
