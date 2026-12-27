import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;

import 'support/broken_words.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _anyLength = 99;
const _front = {
  'Home',
  'Library',
  'Books',
  'Search',
  'Search results',
  'Authors',
  'Series',
  'An author',
  'A series',
};

http.Response? _longNames(http.BaseRequest request) {
  final path = request.url.path.split('/api/v2/').last;
  final (kind, names) = switch (path) {
    'authors' => (
      path,
      const [
        ('Charlotte Perkins Gilman', 41, 'reading', 3),
        ('Francesca Hodgson Bennett', 12, 'unread', 7),
      ],
    ),
    'series' => (
      path,
      const [
        ('The Chronicles of the Lantern Keepers of Harrow', 12, 'unread', 0),
        ('A House with Seven Doors', 7, 'reading', 2),
      ],
    ),
    _ => ('', const <(String, int, String, int)>[]),
  };
  if (names.isEmpty) return null;
  return http.Response(
    jsonEncode({
      kind: [
        for (final (name, books, status, read) in names)
          {
            'id': name,
            'name': name,
            'books': books,
            'read': read,
            'status': status,
            'letter': name.replaceFirst('The ', '')[0],
            if (kind == 'series') 'author': 'Charlotte Perkins Gilman',
            'covers': <Object>[],
          },
      ],
    }),
    200,
    headers: {'content-type': 'application/json'},
  );
}

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  test('every front page is looked at', () {
    expect({for (final page in phonePages) page.name}, containsAll(_front));
  });

  void check(PhonePage page, String what, Map<String, Object> replies) {
    for (final (window, scale) in const [
      (Size(402, 874), 3.12),
      (Size(375, 667), 3.12),
      (Size(402, 874), 1.94),
    ]) {
      testWidgets('$what keeps its words whole at ${window.width} wide '
          'and text $scale times the size', (tester) async {
        await PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            final broken = brokenWords(tester, upTo: _anyLength);
            final position = PageMeasure(tester).position;
            while (position != null &&
                position.maxScrollExtent.isFinite &&
                position.pixels < position.maxScrollExtent) {
              position.jumpTo(
                math.min(
                  position.pixels + window.height * .7,
                  position.maxScrollExtent,
                ),
              );
              await tour.settle(3);
              broken.addAll(brokenWords(tester, upTo: _anyLength));
            }
            if (page.name == 'Search results') {
              broken.removeWhere((words) => words.contains('is cut off'));
            }
            expect(broken, isEmpty, reason: broken.join('\n'));
          },
          screen: window,
          textScale: scale,
          state: page.state,
          path: page.path,
          layout: page.layout,
          replies: replies,
          music: page.sampleMusic,
        );
      });
    }
  }

  for (final name in const ['Library', 'Empty library']) {
    final page = phonePages.firstWhere((page) => page.name == name);
    for (final (window, scale) in const [
      (Size(402, 380), 1.0),
      (Size(402, 380), 1.35),
      (Size(360, 340), 1.0),
      (Size(480, 400), 1.0),
    ]) {
      testWidgets('$name keeps its words whole in a low window of '
          '${window.width} by ${window.height} at $scale', (tester) async {
        await PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            final broken = brokenWords(tester, upTo: _anyLength)
              ..removeWhere((words) => words.contains('is cut off'));
            expect(broken, isEmpty, reason: broken.join('\n'));
          },
          screen: window,
          edges: FakeViewPadding.zero,
          textScale: scale,
          state: page.state,
          path: page.path,
          layout: page.layout,
          replies: page.replies,
          music: page.sampleMusic,
        );
      });
    }
  }

  for (final page in phonePages) {
    if (!_front.contains(page.name)) continue;
    check(page, page.name, page.replies);
    if (page.name == 'Authors' || page.name == 'Series') {
      check(page, '${page.name} with long names', {'*': _longNames});
    }
  }
}
