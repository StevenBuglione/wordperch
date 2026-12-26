import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/word_lookup.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'support/phone_tour.dart';

const Json _defined = {
  'word': 'tide',
  'definition': 'The rise and fall of the sea.',
  'partOfSpeech': 'noun',
  'definedBy': 'dictionary',
  'upTo': 1,
  'count': 0,
  'moments': <Json>[],
};

const Json _undefined = {
  'word': 'tide',
  'needsAccount': true,
  'upTo': 1,
  'count': 0,
  'moments': <Json>[],
};

Json _accounts({bool private = false}) => {
  'bookPrivate': private,
  'models': [
    {
      'id': 'account:c1',
      'label': 'ChatGPT',
      'service': 'ChatGPT',
      'destination': 'openai',
      'billing': 'chatgpt-plan',
      'status': 'ready',
      'tasks': ['explain', 'ask', 'recap', 'quiz', 'xray', 'word'],
    },
  ],
};

http.Response _said(Json body) => http.Response.bytes(
  utf8.encode(jsonEncode(body)),
  200,
  headers: {'content-type': 'application/json'},
);

class _Page {
  _Page(this.tour, this.reader, this.lookup);
  final PhoneTour tour;
  final ReadingSession reader;
  final ValueChanged<PickedWord> lookup;

  static Future<void> open(
    WidgetTester tester,
    Future<void> Function(_Page page) body, {
    required Json answer,
    Map<String, Object> replies = const {},
    String language = 'en',
  }) => PhoneTour.run(
    tester,
    screen: const Size(402, 874),
    settings: const {'reader.layout': 'scroll'},
    replies: {
      'POST books/test/word': answer,
      'GET me/preferences': {
        'values': {'ui.language': language},
      },
      ...replies,
    },
    (tour) async {
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      final page = tester.widget<PageBody>(find.byType(PageBody).first);
      await body(_Page(tour, page.reader, page.lookup!));
    },
  );

  Future<PickedWord> hold(String text) async {
    final at = reader.text.indexOf(text);
    final range = (start: at, end: at + text.length);
    final word = PickedWord.from(reader.text, range)!;
    lookup(word);
    await tour.settle(20);
    return word;
  }

  ({String href, int offset}) get place =>
      (href: reader.href, offset: reader.offset);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final language in ['en', 'es']) {
    testWidgets('a saved word is kept with its passage and said in $language', (
      tester,
    ) async {
      final saved = <Json>[];
      http.Response? keep(http.BaseRequest request) {
        saved.add(jsonDecode((request as http.Request).body) as Json);
        return null;
      }

      await _Page.open(
        tester,
        language: language,
        answer: _defined,
        replies: {'POST books/test/notes': keep},
        (page) async {
          final word = await page.hold('tide');
          final words = ReaderStrings(language);
          expect(find.text('The rise and fall of the sea.'), findsOneWidget);
          await page.tour.tap(words.readerWordSave);
          expect(
            saved.single['body'],
            '(noun) The rise and fall of the sea. #word',
          );
          expect(
            (saved.single['start'], saved.single['end']),
            (word.range.start, word.range.end),
          );
          expect(find.text(words.readerWordSaved('tide')), findsOneWidget);
        },
      );
    });
  }

  testWidgets('a mention opens its passage and leads back to the same place', (
    tester,
  ) async {
    final answer = {..._defined, 'count': 2, 'firstChapter': 1};
    await _Page.open(tester, answer: answer, (page) async {
      final chapters = page.reader.edition.chapters;
      answer['moments'] = [
        {'chapter': 2, 'quote': 'It came', 'href': chapters[1], 'start': 5},
      ];
      final before = page.place;
      expect(before.href, isNot(chapters[1]));
      await page.hold('tide');
      await page.tour.tap('Mentions');
      expect(find.text('2 mentions  ·  First in Chapter 1'), findsOneWidget);
      await page.tour.tap('It came');
      expect(page.place, (href: chapters[1], offset: 5));
      await page.tour.tap('Back to where you were');
      expect(page.place, before);
    });
  });

  testWidgets('the word survives a turned phone, and closing keeps the place', (
    tester,
  ) async {
    final saved = <Json>[];
    http.Response? keep(http.BaseRequest request) {
      saved.add(jsonDecode((request as http.Request).body) as Json);
      return null;
    }

    await _Page.open(
      tester,
      answer: _defined,
      replies: {'POST books/test/notes': keep},
      (page) async {
        final before = page.place;
        await page.hold('tide');
        await page.tour.tap('Close word');
        expect(page.place, before);

        final word = await page.hold('tide');
        tester.view.physicalSize = const Size(874, 402);
        await page.tour.settle(20);
        expect(find.text('The rise and fall of the sea.'), findsOneWidget);
        tester.view.physicalSize = const Size(402, 874);
        await page.tour.settle(20);
        await page.tour.tap('Save word');
        expect(
          (saved.single['start'], saved.single['end']),
          (word.range.start, word.range.end),
        );
        expect(page.reader.href, before.href);
      },
    );
  });

  for (final language in ['en', 'es']) {
    testWidgets('the sheet says who answers before it sends, in $language', (
      tester,
    ) async {
      final sent = <Json>[];
      final reply = Completer<void>();
      final words = ReaderStrings(language);
      await _Page.open(
        tester,
        language: language,
        answer: _defined,
        replies: {
          'GET me/intelligence': _accounts(),
          'POST books/test/word': (http.BaseRequest request) async {
            final body = jsonDecode((request as http.Request).body) as Json;
            sent.add(body);
            if (body['choice'] == 'source') return _said(_undefined);
            await reply.future;
            return _said({..._defined, 'definedBy': 'ai'});
          },
        },
        (page) async {
          await page.hold('tide');
          expect(find.text(words.readerWordAnswers('ChatGPT')), findsOneWidget);
          expect(find.text('The rise and fall of the sea.'), findsNothing);
          expect(sent.map((one) => one['choice']), ['source', 'account:c1']);
          reply.complete();
          await page.tour.settle(20);
          expect(find.text('The rise and fall of the sea.'), findsOneWidget);
          expect(find.text(words.readerWordAnswers('ChatGPT')), findsOneWidget);
        },
      );
    });

    testWidgets('a private book sends no word and says so in $language', (
      tester,
    ) async {
      final sent = <Json>[];
      final words = ReaderStrings(language);
      await _Page.open(
        tester,
        language: language,
        answer: _defined,
        replies: {
          'GET me/intelligence': _accounts(private: true),
          'POST books/test/word': (http.BaseRequest request) async {
            sent.add(jsonDecode((request as http.Request).body) as Json);
            return _said(_undefined);
          },
        },
        (page) async {
          await page.hold('tide');
          expect(find.text(words.readerWordBookPrivate), findsOneWidget);
          expect(find.text(words.readerWordDefineNeedsAccount), findsNothing);
          await page.tour.tap(words.readerWordTabTranslate);
          await page.tour.tap(words.readerWordLangFr);
          expect(find.text(words.readerWordBookPrivate), findsOneWidget);
          expect(sent.map((one) => one['choice']), ['source']);
        },
      );
    });
  }

  testWidgets('a word in the server dictionary goes to no account', (
    tester,
  ) async {
    final sent = <Json>[];
    await _Page.open(
      tester,
      answer: _defined,
      replies: {
        'GET me/intelligence': _accounts(),
        'POST books/test/word': (http.BaseRequest request) async {
          sent.add(jsonDecode((request as http.Request).body) as Json);
          return _said(_defined);
        },
      },
      (page) async {
        await page.hold('tide');
        expect(find.text('The rise and fall of the sea.'), findsOneWidget);
        expect(find.textContaining('It gets this sentence'), findsNothing);
        expect(sent.map((one) => one['choice']), ['source']);
      },
    );
  });

  testWidgets('when nothing was sent the sheet gives the reason instead', (
    tester,
  ) async {
    const reason = 'This word isn’t in the synced passage yet.';
    await _Page.open(
      tester,
      answer: {..._undefined, 'defineReason': reason},
      replies: {'GET me/intelligence': _accounts()},
      (page) async {
        await page.hold('tide');
        expect(find.text(reason), findsOneWidget);
        expect(find.textContaining('It gets this sentence'), findsNothing);
      },
    );
  });
}
