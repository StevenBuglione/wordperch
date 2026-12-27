import 'chat_models.dart';

enum ModelTrait {
  picks,
  quickEveryday,
  thoroughEveryday,
  quick,
  thorough,
  everyday,
  older,
  heavy,
  paid,
  free,
}

RegExp _said(String words) => RegExp('\\b(?:$words)\\b', caseSensitive: false);

final _picks = _said('(?:picks|chooses|selects) (?:the|a|your) model');
final _quick = _said(
  'fast|faster|fastest|quick|quickest|quickly|lightweight|low[- ]latency',
);
final _thorough = _said(
  'most (?:capable|intelligent|powerful|advanced)|smartest|frontier|flagship|complex|thorough|in-depth|hardest|toughest|ambitious',
);
final _everyday = _said(
  'everyday|day-to-day|go-to|general[- ]purpose|all-round|versatile|balanced',
);
final _older = _said('previous|older|legacy|last[- ]generation');
final _heavy = _said(
  r'more (?:of your )?(?:usage|limits?)|(?:usage|limits?) (?:\S+ ){0,3}faster|higher usage',
);
final _denied = RegExp(
  r"\b(?:not|isn['’]t|less|never|without)\b[^.,;]*",
  caseSensitive: false,
);

List<ModelTrait> traitsOf(Model model) {
  final about = (model.description ?? '').replaceAll(_denied, ' ');
  bool says(RegExp words) => words.hasMatch(about);
  final quick = says(_quick), thorough = says(_thorough);
  final everyday = says(_everyday);
  return [
    if (says(_picks))
      ModelTrait.picks
    else if (quick && everyday)
      ModelTrait.quickEveryday
    else if (thorough && everyday)
      ModelTrait.thoroughEveryday
    else if (thorough)
      ModelTrait.thorough
    else if (quick)
      ModelTrait.quick
    else if (everyday)
      ModelTrait.everyday,
    if (says(_older)) ModelTrait.older,
    if (says(_heavy)) ModelTrait.heavy,
    if (model.free)
      ModelTrait.free
    else if (model.price != null || model.costs)
      ModelTrait.paid,
  ];
}

typedef MoreModels = ({ModelAccount account, List<Model> models});

class ModelShelf {
  ModelShelf(ChatModels models, ModelId? current) {
    const most = 5;
    final wanted = <ModelId>{};
    void want(Model? model) {
      if (model != null && model.enabled && wanted.length < most) {
        wanted.add(model.id);
      }
    }

    for (final id in [?current, ...models.recent]) {
      want(models.resolve(id, exact: true));
    }
    for (final account in models.accounts) {
      if (account.models.any((model) => wanted.contains(model.id))) continue;
      want(account.models.where((model) => model.enabled).firstOrNull);
    }
    for (final account in models.accounts) {
      if (account.models.isEmpty) continue;
      final ready = [
        for (final model in account.models)
          if (model.enabled) model,
      ];
      final shown = ready.where((model) => wanted.contains(model.id)).toList();
      inUse.addAll(shown);
      if (ready.isEmpty || shown.length < ready.length) {
        more.add((account: account, models: ready));
      }
    }
  }

  final List<Model> inUse = [];
  final List<MoreModels> more = [];
}
