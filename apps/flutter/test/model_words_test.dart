import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/domain/chat_models.dart';
import 'package:wordperch_playground/domain/model_words.dart';

Map<String, Object?> account(String id, List<Map<String, Object?>> models) => {
  'id': id,
  'provider': id,
  'label': id,
  'monogram': id[0],
  'costLine': '',
  'privacyLine': '',
  'models': models,
};

Map<String, Object?> model(String id, {String? about, String? hint}) => {
  'id': id,
  'label': id,
  'description': ?about,
  'hint': ?hint,
};

ChatModels catalog(List<(String, String)> recent) => ChatModels(
  wire.AiModels.fromJson({
    'accounts': [
      account('claude', [
        for (var i = 1; i <= 5; i++) model('c$i'),
        model('c6', hint: 'Sign in again'),
      ]),
      account('chatgpt', [for (var i = 1; i <= 3; i++) model('g$i')]),
      account('router', [for (var i = 1; i <= 40; i++) model('r$i')]),
      account('asleep', [model('a1', hint: 'Sign in again')]),
      account('bare', []),
    ],
    'defaults': <String, Object?>{},
    'favorites': <Object?>[],
    'recent': [
      for (final (account, model) in recent)
        {'account': account, 'model': model},
    ],
  }),
);

List<String?> shown(ChatModels models, (String, String)? current) => [
  for (final model in ModelShelf(
    models,
    current == null ? null : (account: current.$1, model: current.$2),
  ).inUse)
    model.id.model,
];

List<ModelTrait> traits(String? about, {bool free = false, String? price}) {
  final models = ChatModels(
    wire.AiModels.fromJson({
      'accounts': [
        account('any', [
          {...model('m', about: about), 'free': free, 'price': ?price},
        ]),
      ],
      'defaults': <String, Object?>{},
      'favorites': <Object?>[],
      'recent': <Object?>[],
    }),
  );
  return traitsOf(models.accounts.single.models.single);
}

void main() {
  test('the models in use keep the catalog order whichever is chosen', () {
    final models = catalog([('router', 'r9'), ('claude', 'c4')]);
    final order = ['c1', 'c4', 'g1', 'r9'];
    expect(shown(models, ('claude', 'c1')), order);
    models.recent.insert(0, (account: 'claude', model: 'c1'));
    for (final current in [
      ('claude', 'c4'),
      ('router', 'r9'),
      ('claude', 'c1'),
    ]) {
      expect(shown(models, current), order, reason: '$current');
    }
  });

  test('the first view stays short however many models there are', () {
    final models = catalog([for (var i = 1; i <= 30; i++) ('router', 'r$i')]);
    expect(shown(models, ('router', 'r40')), ['r1', 'r2', 'r3', 'r4', 'r40']);
    expect(shown(catalog([]), null), ['c1', 'g1', 'r1']);
  });

  test('every service leads to all it has, and a silent one to signing in', () {
    final shelf = ModelShelf(catalog([]), null);
    expect(
      [
        for (final service in shelf.more)
          (service.account.id, service.models.length),
      ],
      [('claude', 5), ('chatgpt', 3), ('router', 40), ('asleep', 0)],
    );
  });

  test('a description says only what the service itself said', () {
    expect(traits('Latest frontier agentic coding model.'), [
      ModelTrait.thorough,
    ]);
    expect(traits('Most capable for complex work'), [ModelTrait.thorough]);
    expect(traits('Best for everyday, complex tasks'), [
      ModelTrait.thoroughEveryday,
    ]);
    expect(traits('For your toughest challenges'), [ModelTrait.thorough]);
    expect(traits('Fastest for quick answers'), [ModelTrait.quick]);
    expect(traits('Fast and versatile'), [ModelTrait.quickEveryday]);
    expect(traits('ChatGPT picks the model for your plan.'), [
      ModelTrait.picks,
    ]);
    expect(traits('A previous generation model'), [ModelTrait.older]);
    expect(traits('Fast, go-to model for coding and everyday work.'), [
      ModelTrait.quickEveryday,
    ]);
    expect(traits('Previous generation model for complex coding.'), [
      ModelTrait.thorough,
      ModelTrait.older,
    ]);
    expect(traits('Smartest model. Uses more of your limits.'), [
      ModelTrait.thorough,
      ModelTrait.heavy,
    ]);
  });

  test('an unknown or denied description says nothing', () {
    expect(traits(null), isEmpty);
    expect(traits('A 70B mixture of experts model'), isEmpty);
    expect(traits('Not the fastest model'), isEmpty);
    expect(traits('Breakfast ideas'), isEmpty);
  });

  test('what an answer costs is said beside what it is good for', () {
    expect(traits('Quick', price: r'$1 / $5'), [
      ModelTrait.quick,
      ModelTrait.paid,
    ]);
    expect(traits(null, free: true), [ModelTrait.free]);
  });
}
