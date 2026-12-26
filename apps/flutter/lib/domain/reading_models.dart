import '../data/api/models.g.dart' as wire;
import 'wire_values.dart';

const readingTasks = {
  'explain': 'Explain',
  'ask': 'Ask',
  'recap': 'Recaps',
  'quiz': 'Quizzes',
  'xray': 'X-Ray',
  'word': 'Words and translation',
};
final freeModelId = RegExp(
  r'^[a-zA-Z0-9][a-zA-Z0-9_.-]*/[a-zA-Z0-9][a-zA-Z0-9_.-]*:free$',
);

const sharedProgram = 'program-shared';
const programPayers = {'program-account', sharedProgram};
const _accountPayers = {
  ('openrouter', 'personal-credits'),
  ('openai', 'chatgpt-plan'),
  ('anthropic', 'claude-plan'),
};

class ReadingModel {
  ReadingModel(wire.ModelOption v)
    : id = v.id,
      label = v.label,
      service = v.service,
      destination = v.destination,
      billing = v.billing ?? 'local',
      ready = (v.status ?? 'ready') == 'ready',
      tasks = v.tasks;
  final String id, label, service, destination, billing;
  final bool ready;
  final List<String> tasks;
  bool get server =>
      service == 'Ollama' &&
      id.startsWith('local:') &&
      id.length > 6 &&
      destination == 'local' &&
      billing == 'local';
  bool supports(String task) {
    if (!ready || !readingTasks.containsKey(task) || !tasks.contains(task)) {
      return false;
    }
    if (server) return true;
    return account &&
        (programPayers.contains(billing) ||
            _accountPayers.contains((destination, billing)));
  }

  bool get account => id.startsWith('account:') && id.length > 8;
  bool get asDefault => readingTasks.keys.every(supports);
  bool get usable => readingTasks.keys.any(supports);
}

class ModelSettings {
  ModelSettings(Json value) : this.from(wire.IntelligenceState.fromJson(value));
  ModelSettings.from(wire.IntelligenceState value)
    : revision = value.revision ?? 0,
      settings = value.settings ?? const wire.IntelligencePreferences(),
      models = [...?value.models?.map(ReadingModel.new)],
      automatic = value.automaticModelId,
      reviews = value.reviews ?? const [],
      usage = value.usage,
      recent = value.recent ?? const [],
      localState = value.localState ?? 'unconfigured';
  final int revision;
  final wire.IntelligencePreferences settings;
  final List<ReadingModel> models;
  final String? automatic;
  final String localState;
  final List<wire.ModelReview> reviews;
  final List<wire.ModelReceipt> recent;
  final wire.UsageSummary? usage;
  bool get freeOnly => settings.openRouterFreeOnly;
  String? get freeModel => settings.openRouterFreeModel;
  bool get accepted => settings.openRouterFreeAcceptedAt != null;
  bool get connected => models.any((m) => m.account && m.ready);
  String get defaultModel {
    final stored = settings.defaultModel ?? 'auto';
    final option = find(stored);
    return connected && !(option?.account == true && option!.ready)
        ? 'auto'
        : stored;
  }

  String? get autoId {
    final ready = models.where((m) => m.ready).toList();
    final accounts = ready.where((m) => m.account).toList();
    return automatic ??
        (accounts.where((m) => m.asDefault).firstOrNull ??
                accounts.firstOrNull ??
                ready.firstOrNull)
            ?.id;
  }

  ReadingModel? answering(String task) {
    final chosen = switch (tasks[task] ?? 'inherit') {
      'inherit' => defaultModel,
      final id => id,
    };
    final model = find(chosen == 'auto' ? autoId : chosen);
    if (model?.supports(task) ?? false) return model;
    return chosen == 'auto'
        ? models.where((m) => m.account && m.supports(task)).firstOrNull
        : null;
  }

  bool get rankFavorites => settings.rankFavorites;
  List<String> get favorites => settings.favorites ?? const [];
  Map<String, String> get tasks => settings.tasks ?? const {};
  ReadingModel? find(String? id) => models.where((m) => m.id == id).firstOrNull;
  ReadingModel? get effective =>
      find(defaultModel == 'auto' ? autoId : defaultModel);
  String label(String id) => switch (id) {
    'auto' => 'Automatic',
    'source' => 'Sources only',
    'inherit' => 'Use default',
    _ => find(id)?.label ?? 'Unavailable',
  };
  List<ReadingModel> get ranked => [
    for (final id in favorites) ?find(id),
    for (final option in models)
      if (!favorites.contains(option.id)) option,
  ];
  List<String> choices(String? task) {
    final eligible = ranked.where(
      (m) => task == null
          ? m.asDefault && (m.account || !connected)
          : m.supports(task),
    );
    return [
      if (task != null) 'inherit',
      if (task != null || !connected) 'source',
      if (eligible.any((m) => m.id == autoId)) 'auto',
      for (final m in eligible) m.id,
    ];
  }

  Json choose(String? task, String id) {
    if (!choices(task).contains(id)) {
      throw const ApiFailure(400, 'model_unavailable');
    }
    if (task == null) return {'defaultModel': id};
    final next = Map.of(tasks);
    if (id == 'inherit') {
      next.remove(task);
    } else {
      next[task] = id;
    }
    return {'tasks': next};
  }

  Json useAll(String id) {
    final model = find(id);
    if (model == null || !model.usable || model.server) {
      throw const ApiFailure(400, 'model_unavailable');
    }
    return {
      'tasks': {
        ...tasks,
        for (final task in readingTasks.keys.where(model.supports)) task: id,
      },
    };
  }

  bool get resettable =>
      tasks.isNotEmpty ||
      favorites.isNotEmpty ||
      rankFavorites ||
      !{'auto', 'source'}.contains(defaultModel);
}
