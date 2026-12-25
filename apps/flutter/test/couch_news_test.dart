import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/couch/news.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/tv/themes.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/tv_sofa.dart';

const _w = ReaderStrings('en');

http.Response _json(Object body) => http.Response(
  jsonEncode(body),
  200,
  headers: {'content-type': 'application/json'},
);

Map<String, Object?> _item(String kind, String title, {String? book}) => {
  'id': title,
  'kind': kind,
  'at': 1766620800,
  'title': title,
  'body': 'Ready to read',
  'bookId': ?book,
  'unread': true,
};

Future<void> _account(Couch couch, String row) async {
  await couch.press(Remote.arrowUp);
  await couch.along(Remote.arrowRight, 'Account');
  await couch.press(Remote.select);
  await couch.settle();
  await couch.along(Remote.arrowDown, row, most: 5);
  await couch.press(Remote.select);
  await couch.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('what is new shows books, opens one, and tells no secrets', (
    tester,
  ) async {
    final asked = <String>[];
    http.Response? inbox(http.BaseRequest request) {
      asked.add('${request.method} ${request.url.path}');
      return request.url.path.endsWith('/me/inbox')
          ? _json({
              'unread': 5,
              'items': [
                _item('book', 'The Lantern', book: 'test'),
                _item('books', '12 new books'),
                _item('security', 'A new phone signed in'),
                _item('loan', 'Robin lent you a book'),
                _item('reply', 'About your message'),
              ],
            })
          : null;
    }

    await Couch.app(tester, (couch) async {
      await _account(couch, _w.couchNews);
      expect(find.byType(CouchNews), findsOneWidget);
      for (final hidden in [
        'A new phone signed in',
        'Robin lent you a book',
        'About your message',
      ]) {
        expect(find.text(hidden), findsNothing);
      }
      expect(find.text('12 new books'), findsOneWidget);
      expect(couch.focused, startsWith('The Lantern'));
      await couch.press(Remote.select);
      await couch.settle(20);
      expect(find.byType(CouchBook), findsOneWidget);
      expect(asked.where((call) => call.endsWith('/seen')), isEmpty);
    }, replies: {'*': inbox});
  });

  testWidgets('nothing new is said in words', (tester) async {
    await Couch.app(
      tester,
      (couch) async {
        await _account(couch, _w.couchNews);
        expect(find.text(_w.libraryInboxNothingNew), findsOneWidget);
        expect(find.text(_w.couchNewsNone), findsOneWidget);
      },
      replies: {
        '*': (http.BaseRequest request) =>
            request.url.path.endsWith('/me/inbox')
            ? _json({'unread': 0, 'items': const <Object>[]})
            : null,
      },
    );
  });

  for (final (goals, scale) in [(true, 1.0), (true, 1.3), (false, 1.0)]) {
    testWidgets('activity ${goals ? 'with' : 'without'} goals, text $scale', (
      tester,
    ) async {
      await Couch.app(
        tester,
        (couch) async {
          await _account(couch, _w.clientReadingActivity);
          expect(tester.takeException(), isNull);
          final shown = goals ? findsOneWidget : findsNothing;
          expect(find.text(_w.couchGoalMinutes(30)), shown);
          expect(find.text(_w.optionsGoalOf(12)), shown);
        },
        textScale: scale,
        replies: {
          '*': (http.BaseRequest request) =>
              request.url.path.endsWith('/me/stats')
              ? _json({
                  'today': 20220,
                  'zone': 'UTC',
                  'minutesToday': 18,
                  'goals': {
                    'revision': 1,
                    if (goals) ...{'minutesPerDay': 30, 'booksPerYear': 12},
                  },
                  'year': {
                    'minutes': 900,
                    'activeDays': 50,
                    'booksFinished': 4,
                  },
                  'books': const <Object>[],
                })
              : null,
        },
      );
    });
  }

  testWidgets('the language is chosen on the TV and changes at once', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _account(couch, _w.settingsTitle);
      for (
        var i = 0;
        i < 12 && !couch.focused.startsWith('${_w.languageTitle}, ');
        i++
      ) {
        await couch.press(Remote.arrowDown);
      }
      expect(couch.focused, startsWith('${_w.languageTitle}, '));
      await couch.press(Remote.select);
      await couch.along(Remote.arrowDown, 'Español', most: 3);
      await couch.press(Remote.select);
      await couch.settle();
      final style = StyleScope.of(tester.element(find.text('Español')))!;
      expect(style.language, 'es');
      await couch.back();
      expect(couch.focused, 'Idioma, Español');
    });
  });

  testWidgets('lines, letters and words are spaced with Left and Right', (
    tester,
  ) async {
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      final couch = Couch(tester);
      await sofa.press(Remote.select);
      await couch.along(Remote.arrowRight, _w.readerThemesSettings, most: 8);
      await sofa.press(Remote.select);
      await sofa.tour.settle();
      expect(find.byType(TvThemes), findsOneWidget);
      final r = sofa.controls.r;
      for (final (name, now) in [
        (_w.readerLayoutLineSpacing, () => r.look.spacing),
        (_w.readerLayoutLetterSpacing, () => r.look.letters),
        (_w.readerLayoutWordSpacing, () => r.look.wordSpace),
      ]) {
        for (var i = 0; i < 20 && !couch.focused.startsWith(name); i++) {
          await sofa.press(Remote.arrowDown);
        }
        expect(couch.focused, startsWith(name));
        final before = now();
        await sofa.press(Remote.arrowRight);
        expect(now(), greaterThan(before), reason: name);
        await sofa.press(Remote.arrowLeft, 60);
        final least = now();
        await sofa.press(Remote.arrowLeft);
        expect(now(), least, reason: name);
      }
    });
  });
}
