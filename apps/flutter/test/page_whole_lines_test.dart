import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

const _plain =
    'It was time she heard the other side of the story. The town had moved away from the river, one street after another, and the people who stayed had learned to say very little about it.';
const _long =
    'For previous generations the largest questions had been simple ones: when the ferry left, who had the lamp, and whether the children themselves had been counted. Nobody asked for complete explanations.';

class _Mixed extends SampleNovel {
  static const _parts = [
    'The Crossing',
    'Count the steps going down, and count them again coming up.',
    _plain,
    _long,
    'The lamp is low, the river wide,',
    'the bell has lost its tongue,',
    'and no one on the other side',
    'remembers what was sung',
    _long,
    '* * *',
    _plain,
    'The Second Crossing',
    _long,
    _plain,
    'A lamp with a good wick',
    'Two lengths of rope',
    'The brass key',
    _long,
    _plain,
    _long,
  ];

  @override
  String text(String title) =>
      title == titles.first ? _parts.join('\n\n') : super.text(title);

  @override
  List<Json> marks(String title) {
    final source = text(title);
    Json mark(String kind, String words, [int? level]) {
      final at = source.indexOf(words);
      return {
        'kind': kind,
        'level': ?level,
        'start': at,
        'end': at + words.length,
      };
    }

    return [
      mark('heading', title, 1),
      if (title == titles.first) ...[
        mark('epigraph', _parts[1]),
        mark('heading', 'The Second Crossing', 2),
      ],
    ];
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final scale in const [.8, 1.0, 1.12, 1.4, 2.0]) {
    for (final justify in const ['off', 'on']) {
      testWidgets('Pages end on a whole line at $scale, justified $justify', (
        tester,
      ) async {
        await PhoneTour.run(
          tester,
          (tour) async {
            await tour.show(ReadingPage(tour.session, tour.book, null));
            await tour.settle(40);
            final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
            var pages = 0;
            while (true) {
              final drawn = find
                  .byElementPredicate((e) => e.renderObject is RenderEditable)
                  .evaluate()
                  .map((e) => e.renderObject! as RenderEditable)
                  .first;
              final room = drawn.size.height;
              expect(
                drawn.getMaxIntrinsicHeight(drawn.size.width),
                lessThanOrEqualTo(room + .1),
                reason: 'page ${pages + 1}',
              );
              pages++;
              final before = r.offset;
              if (r.visiblePage!.end >= r.text.length) break;
              r.turnPage!(true);
              await tour.settle(8);
              expect(r.offset, greaterThan(before));
            }
            expect(pages, greaterThan(1));
          },
          screen: const Size(402, 874),
          novel: _Mixed(),
          settings: {
            'reader.layout': 'pages',
            'reader.turn': 'slide',
            'reader.textScale': '$scale',
            'reader.justify': justify,
          },
        );
      });
    }
  }
}
