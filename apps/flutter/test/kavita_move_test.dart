import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/admin/kavita_move.dart';
import 'package:wordperch_playground/reader/device_style.dart';

import 'support/phone_tour.dart';
import 'support/server_libraries.dart';

const _review = {
  'reviewId': '7d0d6fb6-6d3a-4a7e-9d3a-0c7d1f6a2b11',
  'currentGeneration': 3,
  'nextGeneration': 4,
  'origin': 'https://new-kavita.example.test',
  'version': '0.8.7',
  'availableLibraries': 3,
  'archived': {'readers': 5, 'titles': 1284, 'checkpoints': 46},
  'expiresAt': 1767216000,
  'matchesCurrentInstallation': false,
};

http.Response _moved() => http.Response('{"generation":4}', 200);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<List<String>> move(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body, {
    Map<String, Object> review = _review,
    http.Response Function() answer = _moved,
    Size screen = const Size(402, 1200),
    double scale = 1,
    String look = 'DARK',
    String language = 'en',
    String open = 'Move to another Kavita',
    String check = 'Check the new Kavita',
  }) async {
    final sent = <String>[];
    final scenario = libraryScenarios.first;
    await PhoneTour.run(
      tester,
      (tour) async {
        StyleScope.of(tour.context)!.change((s) => s.setLanguage(language));
        await tour.settle();
        await tour.tap(open);
        for (final (key, words) in const [
          ('origin', 'https://new-kavita.example.test'),
          ('authKey', 'synthetic-key'),
        ]) {
          await tester.enterText(find.byKey(ValueKey(key)), words);
        }
        await tour.settle();
        await tour.tap(check);
        await tour.settle(40);
        await body(tour);
      },
      screen: screen,
      textScale: scale,
      appearance: look,
      path: scenario.path,
      replies: {
        ...scenario.replies,
        for (final (step, reply) in [
          ('preview', () => http.Response(jsonEncode(review), 200)),
          ('activate', answer),
        ])
          'POST admin/library/replacement/$step': (http.BaseRequest request) {
            sent.add('$step ${(request as http.Request).body}');
            return reply();
          },
      },
    );
    return sent;
  }

  Set<String> said(WidgetTester tester) => {
    for (final text in tester.widgetList<Text>(
      find.descendant(of: find.byType(KavitaMove), matching: find.byType(Text)),
    ))
      ?text.data,
  };

  testWidgets('the review says what changes and what stays, then moves', (
    tester,
  ) async {
    final sent = await move(tester, (tour) async {
      final words = said(tester);
      expect(
        words,
        containsAll([
          'https://new-kavita.example.test',
          'Kavita 0.8.7, 3 libraries',
          'This looks like a different Kavita from the one you use now.',
          'Books come from this Kavita',
          'Everyone signs in to Kavita again',
          '5',
          'Its list of your books until now',
          '1,284',
          'Places in those books',
          '46',
          'You can’t undo this.',
        ]),
      );
      expect(words.join(' '), isNot(contains(RegExp('generation|install'))));
      await tour.tap('Move to this Kavita');
      expect(find.byType(KavitaMove), findsNothing);
      expect(
        find.text(
          'You’ve moved to the new Kavita. Everyone signs in to it again.',
        ),
        findsOneWidget,
      );
    });
    expect(sent, [
      'preview {"origin":"https://new-kavita.example.test","authKey":"synthetic-key"}',
      'activate {"reviewId":"${_review['reviewId']}","authKey":"synthetic-key"}',
    ]);
  });

  testWidgets('going back moves nothing', (tester) async {
    final sent = await move(
      tester,
      review: {..._review, 'matchesCurrentInstallation': true},
      (tour) async {
        expect(find.text('This is the Kavita you already use.'), findsOne);
        await tour.tap('Back');
        await tour.settle(40);
        expect(find.byType(KavitaMove), findsNothing);
      },
    );
    expect(sent, hasLength(1));
  });

  testWidgets('a check that is out of date asks for another one', (
    tester,
  ) async {
    await move(
      tester,
      answer: () => http.Response(
        '{"code":"source_review_expired","message":"","requestId":"r"}',
        409,
        headers: {'content-type': 'application/json'},
      ),
      (tour) async {
        await tour.tap('Move to this Kavita');
        expect(find.byType(KavitaMove), findsNothing);
        expect(
          find.text(
            'Something changed since you checked. Check the new Kavita again.',
          ),
          findsOneWidget,
        );
      },
    );
  });

  for (final (look, scale, screen) in const [
    ('DARK', 1.0, Size(402, 874)),
    ('PAPER', 1.0, Size(402, 874)),
    ('DARK', 2.0, Size(320, 874)),
    ('PAPER', 2.0, Size(320, 874)),
  ]) {
    testWidgets('the review fits in Spanish, $look at $scale', (tester) async {
      await move(
        tester,
        look: look,
        scale: scale,
        screen: screen,
        language: 'es',
        open: 'Cambiar a otro Kavita',
        check: 'Comprobar el nuevo Kavita',
        (tour) async {
          expect(tester.takeException(), isNull);
          expect(said(tester), contains('Qué conserva tu servidor'));
          expect(said(tester), isNot(contains('What changes')));
          await tester.scrollUntilVisible(
            find.text('Cambiar a este Kavita'),
            200,
            scrollable: find
                .descendant(
                  of: find.byType(KavitaMove),
                  matching: find.byType(Scrollable),
                )
                .first,
          );
          expect(find.text('No se puede deshacer.'), findsOneWidget);
        },
      );
    });
  }
}
