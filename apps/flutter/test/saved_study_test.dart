import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

const _note = {
  'id': 'explained',
  'bookId': 'test',
  'bookTitle': 'The River Gate',
  'editionId': 'sample-0',
  'kind': 'study',
  'title': 'Chapter 2',
  'chapter': 2,
  'href': 'b#937',
  'quote': 'A gull landed on the old post and shook its wings.',
  'body':
      'She keeps the key near because it is all she has left.\n\n#explanation',
  'revision': 1,
  'createdAt': 1700005200000,
  'updatedAt': 1700005200000,
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a saved explanation opens at its passage with no AI account', (
    tester,
  ) async {
    final asked = <String>[];
    http.Response? watch(http.BaseRequest request) {
      asked.add('${request.method} ${request.url.path}');
      return null;
    }

    await PhoneTour.run(
      tester,
      screen: const Size(422, 884),
      novel: SampleNovel(),
      replies: {
        'GET notebook': {
          'notes': <Json>[_note],
        },
        'GET me/intelligence': {'models': <Json>[]},
        '*': watch,
      },
      (tour) async {
        await tour.visit(['highlights']);
        await tour.tap('Notes');
        await tour.settle(20);
        await tour.tapStarting('Chapter 2');
        await tour.settle(20);
        expect(find.text(_note['quote']! as String), findsOneWidget);
        asked.clear();
        await tour.tap('Read passage');
        await tour.settle(60);
        final reader = tester.widget<PageBody>(find.byType(PageBody)).reader;
        final passage = reader.text.indexOf(_note['quote']! as String);
        expect(_note['href'], '${reader.href}#$passage');
        expect(reader.offset, inExclusiveRange(0, passage + 1));
        expect(
          asked.where((one) => one.startsWith('POST')),
          everyElement(anyOf(endsWith('/prepare'), endsWith('/voice/ready'))),
        );
      },
    );
  });
}
