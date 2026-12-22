import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show ConsentTerms, ModelOption;
import 'package:wordperch_playground/data/reading_models.dart';
import 'package:wordperch_playground/data/spending.dart';
import 'package:wordperch_playground/domain/model_review.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/intelligence/consent.dart';
import 'package:wordperch_playground/reader/intelligence/model_controls.dart';

import 'reader_models_test.dart' show ok;
import 'reader_ui_test.dart' show fixture;

Json terms({bool metered = true}) => {
  'provider': metered ? 'openrouter' : 'openai',
  'label': metered ? 'OpenRouter' : 'OpenAI API',
  'recipients': ['example.test'],
  'keysPage': 'https://example.test/keys',
  'limitsPage': 'https://example.test/limits',
  'metered': metered,
  'cost': 'Your key',
  'dataHandling': 'Terms',
};
Json model(String id, {String? route, String? payer}) => {
  'id': id,
  'label': id,
  'tasks': readingTasks.keys.toList(),
  'service': 'Ollama',
  'destination': route ?? 'local',
  'billing': payer ?? 'local',
};
Json sample() => {
  'revision': 9,
  'settings': {
    'tasks': {'ask': 'source'},
    'favorites': ['missing', 'local:b'],
    'chatFavorites': [
      {'account': 'book', 'model': 'test'},
    ],
  },
  'models': [
    model('local:a'),
    model('local:b'),
    model('account:one', route: 'openai', payer: 'chatgpt-plan'),
    model('account:two', route: 'openrouter', payer: 'personal-credits'),
    model('account:fake'),
    model('local:fake', route: 'openai', payer: 'chatgpt-plan'),
    {...model('local:offline'), 'status': 'offline'},
  ],
  'reviews': [
    for (final m in ['local:a', 'local:b'])
      {
        'pack': 'explain-v1',
        'cohort': 'a' * 64,
        'task': 'explain',
        'modelId': m,
        'answerable': 17,
        'abstained': 7,
        'useful': m == 'local:a' ? 17 : 16,
        'coldP95Ms': 100,
        'warmP95Ms': m == 'local:a' ? 50 : 30,
      },
  ],
};

void main() {
  test('a program from a plugin powers the tasks it offers', () {
    for (final payer in programPayers) {
      final offered = ReadingModel(
        ModelOption.fromJson({
          ...model('account:hello-agent', route: 'Example', payer: payer),
          'status': 'ready',
          'tasks': ['ask', 'quiz'],
        }),
      );
      expect(offered.supports('ask'), isTrue);
      expect(offered.supports('quiz'), isTrue);
      expect(offered.supports('explain'), isFalse);
      expect(offered.server, isFalse);
    }
  });
  test('micro-unit amounts, existing custom choices and exact disclosure', () {
    expect(
      [
        for (final v in [1, 5000, 20000, 100000, 1000000]) spendText(v),
      ],
      [r'$0.000001', r'$0.005', r'$0.02', r'$0.10', r'$1'],
    );
    expect(spendText(10000, 'EUR'), '0.01 EUR');
    final termsNow = ProviderTerms(
      'openrouter',
      ConsentTerms.fromJson({
        ...terms(),
        'consent': {
          'provider': 'openrouter',
          'revision': 3,
          'perTask': 35000,
          'daily': 251000,
          'acceptedAt': 1,
        },
      }),
    );
    expect(termsNow.bounds.requests, [10000, 20000, 35000, 50000, 100000]);
    expect(termsNow.bounds.days, [100000, 200000, 251000, 500000, 1000000]);
    expect(termsNow.changed(termsNow.bounds), isFalse);
    for (final bounds in [
      const SpendBounds(0, 1),
      const SpendBounds(2, 1),
      const SpendBounds(1000001, 10000000),
      const SpendBounds(50, 10000001),
    ]) {
      expect(() => termsNow.change(bounds), throwsA(isA<ApiFailure>()));
    }
    expect(termsNow.change(const SpendBounds(50000, 100000)).toJson(), {
      'perTask': 50000,
      'daily': 100000,
      'revision': 3,
    });
    final external = ProviderTerms(
      'openai',
      ConsentTerms.fromJson(terms(metered: false)),
    );
    expect(external.company, 'OpenAI');
    expect(external.change(external.bounds).toJson(), isEmpty);
    expect(
      () => ProviderTerms(
        'openrouter',
        ConsentTerms.fromJson(terms(metered: false)),
      ),
      throwsA(isA<ApiFailure>()),
    );
  });
  test(
    'a connected account is the default and task overrides respect grants',
    () {
      final s = ModelSettings(sample());
      expect(s.choices(null), ['auto', 'account:one', 'account:two']);
      expect(s.autoId, 'account:one');
      expect(s.choices('explain'), [
        'inherit',
        'source',
        'auto',
        'local:b',
        'local:a',
        'account:one',
        'account:two',
      ]);
      expect(s.choices('word'), contains('account:one'));
      expect(s.choices('word'), isNot(contains('account:fake')));
      expect(s.choose('ask', 'inherit'), {'tasks': <String, String>{}});
      expect(s.useAll('account:one'), {
        'tasks': {for (final task in readingTasks.keys) task: 'account:one'},
      });
      expect(s.choose(null, 'account:one'), {'defaultModel': 'account:one'});
      expect(() => s.choose(null, 'source'), throwsA(isA<ApiFailure>()));
      expect(() => s.useAll('account:fake'), throwsA(isA<ApiFailure>()));
      expect(
        () => s.choose('ask', 'local:offline'),
        throwsA(isA<ApiFailure>()),
      );
    },
  );
  test('review pack rejects partial cohorts, ties and changed grants', () {
    final sampleData = sample();
    final advice = suggestions(ModelSettings(sampleData));
    expect(advice[Priority.fast]?.model.id, 'local:b');
    expect(advice[Priority.balanced]?.model.id, 'local:b');
    expect(advice[Priority.quality]?.model.id, 'local:a');
    (sampleData['reviews'] as List)
            .cast<Map<String, dynamic>>()
            .last['warmP95Ms'] =
        50;
    expect(
      suggestions(ModelSettings(sampleData)),
      isNot(contains(Priority.fast)),
    );
    (sampleData['reviews'] as List)
            .cast<Map<String, dynamic>>()
            .last['cohort'] =
        'b' * 64;
    expect(suggestions(ModelSettings(sampleData)), isEmpty);
    final stale = sample();
    (stale['models'] as List).cast<Map<String, dynamic>>().first['status'] =
        'offline';
    expect(suggestions(ModelSettings(stale)), isEmpty);
  });
  test(
    'reader revision, unrelated preferences and free identifier stay intact',
    () async {
      final inputs = <Json>[];
      final api = fixture(
        intercept: (r) async {
          expect(r.headers['X-WordPerch-Reader'], 'r');
          inputs.add(jsonDecode(r.body) as Json);
          return ok(sample());
        },
      );
      final remote = ReadingModels(api, 'r'), s = ModelSettings(sample());
      for (final wrong in [
        'provider/a',
        'provider/a:paid',
        'a/:free',
        'x/b c:free',
        'x/b:free?',
      ]) {
        await expectLater(
          remote.save(s, {'openRouterFreeModel': wrong}),
          throwsA(isA<ApiFailure>()),
        );
      }
      await remote.save(s, {'openRouterFreeModel': 'p-1/a.b:free'});
      expect(inputs.single, {
        'revision': 9,
        'settings': {
          ...s.settings.toJson(),
          'openRouterFreeModel': 'p-1/a.b:free',
        },
      });
    },
  );
  test('display cannot read spending or write preferences', () async {
    final api = fixture(
      tv: true,
      intercept: (r) async => fail('Unexpected request to ${r.url.path}'),
    );
    final remote = Spending(api, 'r');
    final t = ProviderTerms('openrouter', ConsentTerms.fromJson(terms()));
    await expectLater(remote.read('openrouter'), throwsA(isA<ApiFailure>()));
    await expectLater(remote.allow(t, t.bounds), throwsA(isA<ApiFailure>()));
    await expectLater(
      ReadingModels(api, 'r').save(ModelSettings(sample()), {}),
      throwsA(isA<ApiFailure>()),
    );
  });
  testWidgets('conflicting limit update makes no automatic second attempt', (
    tester,
  ) async {
    var calls = 0;
    final api = fixture(
      intercept: (r) async {
        calls++;
        return http.Response('{"code":"intelligence_conflict"}', 409);
      },
    );
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: ListView(
            children: [
              ConsentPanel(
                Spending(api, 'r'),
                ProviderTerms('openrouter', ConsentTerms.fromJson(terms())),
              ),
            ],
          ),
        ),
      ),
    );
    final allow = find.text('Allow OpenRouter');
    await tester.ensureVisible(allow);
    await tester.tap(allow);
    await tester.pumpAndSettle();
    expect(find.textContaining('Reopen'), findsOneWidget);
    expect(
      tester
          .widget<FilledButton>(
            find.widgetWithText(FilledButton, 'Allow OpenRouter'),
          )
          .onPressed,
      isNull,
    );
    expect(calls, 1);
  });
  for (final d in Display.values) {
    testWidgets('${d.name} reading preferences and spending boundaries', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final writes = <String>[];
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          if (r.method != 'GET') writes.add(r.url.path);
          return ok(sample());
        },
      );
      await t.pumpWidget(
        DisplayScope(
          d.couch,
          child: MaterialApp(
            home: Scaffold(
              body: ListView(
                children: [
                  ModelControls(ReadingModels(api, 'r')),
                  ConsentPanel(
                    Spending(api, 'r'),
                    ProviderTerms(
                      'openai',
                      ConsentTerms.fromJson(terms(metered: false)),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      if (d.couch) {
        expect(find.text('Available on this TV'), findsOneWidget);
        expect(find.text('By feature'), findsNothing);
        expect(find.text('Allow OpenAI'), findsNothing);
      } else {
        await t.tap(find.text('By feature'));
        await t.pumpAndSettle();
        await t.tap(find.text('Explain'));
        await t.pumpAndSettle();
        expect(find.text('Tested for Explain'), findsOneWidget);
        expect(t.takeException(), isNull);
      }
      expect(writes, isEmpty);
    });
  }
}
