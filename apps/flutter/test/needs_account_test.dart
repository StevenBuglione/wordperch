import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/word_lookup.dart';
import 'package:wordperch_playground/reader/intelligence/connect_here.dart';
import 'package:wordperch_playground/reader/notebook/whole_making.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';
import 'support/reader_key.dart';

const _connect = 'Connect an AI account';
const _phone = Size(402, 874), _wide = Size(1440, 900);

Future<void> _addKey(WidgetTester tester, PhoneTour tour) async {
  await tour.tap('OpenRouter');
  await tester.enterText(find.byType(EditableText).last, goodKey);
  await tour.settle(4);
  await tester.testTextInput.receiveAction(TextInputAction.done);
  await tour.settle(30);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in [_phone, _wide]) {
    testWidgets('a word asks for an account and is then defined, '
        '${screen.width} wide', (tester) async {
      final key = ReaderKey();
      http.Response word(http.BaseRequest request) {
        final choice =
            (jsonDecode((request as http.Request).body) as Map)['choice'];
        return said({
          'word': 'tide',
          'upTo': 1,
          'count': 0,
          'moments': <Object>[],
          if (choice == 'account:openrouter') ...{
            'definition': 'The rise and fall of the sea.',
            'definedBy': 'ai',
          },
        });
      }

      await PhoneTour.run(
        tester,
        screen: screen,
        settings: const {'reader.layout': 'scroll'},
        replies: {...key.replies, 'POST books/test/word': word},
        (tour) async {
          final book = await tour.session.catalog.book('test');
          await tour.show(ReadingPage(tour.session, book, null));
          await tour.settle(40);
          final page = tester.widget<PageBody>(find.byType(PageBody).first);
          final at = page.reader.text.indexOf('tide');
          page.lookup!(
            PickedWord.from(page.reader.text, (start: at, end: at + 4))!,
          );
          await tour.settle(20);
          expect(tour.labels, contains('Defining words needs an AI account.'));
          await tour.tap(_connect);
          await _addKey(tester, tour);
          expect(tour.labels, contains('The rise and fall of the sea.'));
          expect(tour.labels, isNot(contains(_connect)));
        },
      );
    });

    testWidgets('an explanation says it needs an account and leads to one, '
        '${screen.width} wide', (tester) async {
      final key = ReaderKey();
      await PhoneTour.run(tester, screen: screen, replies: key.replies, (
        tour,
      ) async {
        await tour.visit(['notebook']);
        if (screen == _wide) {
          await tester.scrollUntilVisible(
            find.text('All highlights and notes'),
            120,
            scrollable: find
                .ancestor(
                  of: find.text('Recent pages'),
                  matching: find.byType(Scrollable),
                )
                .first,
          );
        }
        await tour.tap('All highlights and notes');
        await tour.tap('The missing bridge');
        await tour.tap('Explain');
        expect(
          tour.labels.join('\n'),
          contains('Connect an AI account for written answers.'),
        );
        await tour.tap(_connect);
        await _addKey(tester, tour);
        expect(tour.labels, isNot(contains(_connect)));
      });
    });
  }

  testWidgets('one page for a book leads to an account when there is none', (
    tester,
  ) async {
    final key = ReaderKey();
    await PhoneTour.run(
      tester,
      screen: _phone,
      replies: {
        ...key.replies,
        'POST me/notebook/books/test/one-page': () =>
            said({'code': 'ai_model_required'}, 422),
      },
      (tour) async {
        final making = WholeMaking(tour.session, 'test');
        addTearDown(making.dispose);
        expect(await making.make(), isFalse);
        tellUnmade(tour.context, making, 'It wasn’t made');
        await tour.settle();
        expect(tour.labels, contains('No AI account is connected.'));
        expect(tour.labels, isNot(contains('It wasn’t made')));
        await tour.tap(_connect);
        await _addKey(tester, tour);
        expect(key.connected, isTrue);
      },
    );
  });

  testWidgets('a TV says to connect on the phone and asks for nothing itself', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      screen: const Size(1920, 1080),
      tv: true,
      replies: ReaderKey().replies,
      (tour) async {
        await tour.show(
          Material(
            child: NeedsAccount(
              tour.session,
              'From the book’s own words.',
              connected: () {},
            ),
          ),
        );
        expect(
          tour.labels.join('\n'),
          contains('Connect an AI account on your phone or the web.'),
        );
        expect(tour.labels, isNot(contains(_connect)));
      },
    );
  });
}
