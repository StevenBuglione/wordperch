import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show ModelOption;
import 'package:wordperch_playground/data/study.dart';
import 'package:wordperch_playground/domain/reading_models.dart';
import 'package:wordperch_playground/reader/study/comparison.dart';
import 'package:wordperch_playground/reader/study/place.dart';

import 'support/phone_tour.dart';

const _passage = 'Sana kept the lamp.';
const _source = {
  'chapter': 1,
  'href': 'a',
  'start': 10,
  'end': 29,
  'quote': _passage,
};
const _explained = {
  'mode': 'explain',
  'upTo': 1,
  'sources': [_source],
};
Json _answer(String words) => {
  ..._explained,
  'blocks': [
    {
      'kind': 'Meaning',
      'sources': [0],
      'ai': true,
      'text': words,
    },
  ],
};
const _route = {
  'operationId': 'first',
  'preparationId': 'prepare',
  'task': 'explain',
  'throughChapter': 1,
  'destination': 'source',
  'recipient': 'WordPerch',
  'billing': 'none',
  'comparisonAllowed': true,
  'cachedModel': {'id': 'local:one', 'label': 'One'},
};
const _second = {
  'id': 'account:two',
  'label': 'Two',
  'service': 'OpenRouter',
  'destination': 'openrouter',
  'billing': 'personal-credits',
  'tasks': ['explain'],
};
const _asked = {'mode': 'explain', 'choice': 'local:one'};

typedef _Sent = ({String name, String body});

Study _study(List<_Sent> sent, {http.Response Function()? answers}) => Study(
  Api(
    Uri.parse('http://localhost'),
    client: MockClient((request) async {
      final name = request.url.pathSegments.last;
      sent.add((name: name, body: request.body));
      http.Response reply(Object data, [int status = 200]) =>
          http.Response.bytes(utf8.encode(jsonEncode(data)), status);
      return switch (name) {
        'prepare' => reply({
          ..._route,
          'operationId': (jsonDecode(request.body) as Json)['operationId'],
          'compareTo': 'first',
          'comparisonAllowed': false,
          'recipient': 'OpenRouter',
          'model': 'Two',
          'modelId': 'account:two',
          'billing': 'personal-credits',
          'destination': 'openrouter',
          'preview': {..._explained, 'preparing': true},
          'excerpts': 1,
          'confirmation': 'confirm',
          'cost': {'currency': 'USD', 'estimate': 10000, 'ceiling': 40000},
        }),
        'run' => answers?.call() ?? reply(_answer('The lamp guides her.')),
        _ => reply(const <String, Object>{}),
      };
    }),
  ),
  'user',
  'book',
);

Future<void> _compared(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour, List<_Sent> sent) body, {
  Size screen = const Size(402, 874),
  http.Response Function()? answers,
  Map<String, Object> replies = const {},
}) => PhoneTour.run(
  tester,
  (tour) async {
    final sent = <_Sent>[];
    await tour.show(
      Scaffold(
        body: SingleChildScrollView(
          child: Comparison(
            _study(sent, answers: answers),
            _asked,
            StudyPlan(_route),
            StudyPage.read(_answer('The lamp matters to Sana.')),
            ReadingModel(ModelOption.fromJson(_second)),
            {},
            StudyPlace(),
            (_) {},
            () {},
          ),
        ),
      ),
    );
    await tour.settle();
    await body(tour, sent);
  },
  screen: screen,
  replies: replies,
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'the second model, its payer, its cost and the text are shown before anything is sent',
    (tester) => _compared(tester, (tour, sent) async {
      expect(find.text('Compare with Two?'), findsOneWidget);
      expect(find.textContaining('OpenRouter'), findsWidgets);
      expect(find.textContaining(r'never more than $0.04'), findsOneWidget);
      expect(find.text('What is sent'), findsOneWidget);
      expect(find.text(_passage), findsOneWidget);
      expect(sent.map((one) => one.name), ['prepare']);
      expect(sent.single.body, isNot(contains('matters to Sana')));

      await tester.tap(find.textContaining('Compare for'));
      await tour.settle();
      expect(sent.map((one) => one.name), ['prepare', 'run']);
      expect(sent.last.body, isNot(contains('matters to Sana')));
      expect(find.text('The lamp matters to Sana.'), findsOneWidget);
      expect(find.text('The lamp guides her.'), findsOneWidget);
      expect(find.text('Read passage'), findsNWidgets(2));
    }, screen: const Size(1280, 800)),
  );

  testWidgets(
    'a second model that fails leaves the first answer',
    (tester) => _compared(
      tester,
      (tour, sent) async {
        await tester.tap(find.textContaining('Compare for'));
        await tour.settle();
        expect(find.text('The lamp matters to Sana.'), findsOneWidget);
        expect(
          find.textContaining('Your original is still here.'),
          findsOneWidget,
        );
      },
      screen: const Size(1280, 800),
      answers: () =>
          http.Response(jsonEncode({'error': 'provider_grant_required'}), 409),
    ),
  );

  testWidgets(
    'the question is asked in Spanish too',
    (tester) => _compared(
      tester,
      (tour, sent) async {
        expect(find.text('Comparar con Two?'), findsNothing);
        expect(find.text('¿Comparar con Two?'), findsOneWidget);
        expect(find.text('Qué se envía'), findsOneWidget);
        await tester.tap(find.text('Ahora no'));
        await tour.settle();
        expect(sent.map((one) => one.name), ['prepare', 'cancel']);
        expect(
          find.text('No se comparó. Tu original sigue aquí.'),
          findsOneWidget,
        );
      },
      replies: {
        'GET me/preferences': {
          'values': {'ui.language': 'es'},
        },
      },
    ),
  );
}
