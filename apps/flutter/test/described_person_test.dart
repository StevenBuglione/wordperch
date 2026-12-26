import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/xray.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

const _pictures = String.fromEnvironment('PICTURES');

const _mention = {
  'chapter': 1,
  'quote': 'Mara held it close as she walked down the path.',
  'href': 'b',
  'start': 60,
  'end': 107,
};

const _source = {
  'chapter': 1,
  'quote': 'Mara counted the ropes twice.',
  'href': 'a',
  'start': 5,
  'end': 34,
};

const Json _person = {
  'name': 'Mara',
  'kind': 'person',
  'upTo': 3,
  'total': 1,
  'chapters': [1],
  'connections': <Json>[],
  'moments': [_mention],
  'offer': {'model': 'ChatGPT'},
};

http.Response _reply(int status, Json body) => http.Response.bytes(
  utf8.encode(jsonEncode(body)),
  status,
  headers: {'content-type': 'application/json'},
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> describe(
    WidgetTester tester,
    http.Response answer,
    Future<void> Function(PhoneTour tour, ReadingSession r) body, {
    required String language,
  }) => PhoneTour.run(
    tester,
    (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      final page = find.byType(ReadingPage);
      final open = tester.widget<ReadingPage>(page);
      final reader = tester.widget<PageBody>(find.byType(PageBody)).reader;
      unawaited(
        openXray(
          tester.element(page),
          open.session,
          open.book,
          reader,
          name: 'Mara',
        ),
      );
      await tour.settle(80);
      final words = ReaderStrings(language);
      expect(find.text(words.readerXrayAnswers('ChatGPT')), findsOneWidget);
      await tour.tap(words.readerXrayDescribe);
      await tour.settle(20);
      if (_pictures.isNotEmpty) {
        await tour.photograph(
          '$_pictures/described-$language-${answer.statusCode}.png',
        );
      }
      await body(tour, reader);
    },
    screen: const Size(402, 874),
    novel: SampleNovel(),
    replies: {
      'GET me/preferences': {
        'values': {'ui.language': language},
      },
      'GET books/test/xray/person': _person,
      'POST books/test/xray/person': (http.BaseRequest _) => answer,
    },
  );

  for (final language in ['en', 'es']) {
    testWidgets('a description opens the passage it rests on, in $language', (
      tester,
    ) async {
      final about = {
        'written': true,
        'because': 'Mara looks after the ropes.',
        'facts': <String>[],
        'moments': [_source],
      };
      await describe(
        tester,
        _reply(200, {..._person, 'about': about, 'offer': null}),
        language: language,
        (tour, reader) async {
          expect(find.text('Mara looks after the ropes.'), findsOneWidget);
          await tour.tap('Mara counted the ropes twice.');
          await tour.settle(40);
          expect((reader.href, reader.offset), ('a', 5));
        },
      );
    });

    testWidgets('without a passage the mentions are shown, in $language', (
      tester,
    ) async {
      await describe(
        tester,
        _reply(502, {'code': 'ai_answer_empty'}),
        language: language,
        (tour, reader) async {
          final words = ReaderStrings(language);
          expect(find.text(words.readerXrayNoPassage), findsOneWidget);
          expect(
            find.text('Mara held it close as she walked down the path.'),
            findsOneWidget,
          );
        },
      );
    });
  }
}
