import '../data/api.dart';
import '../data/discovery.dart' show items;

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

/// Mirrors shared/core study/providers/Capabilities.kt. A familiar label or
/// task alone never makes a personal account eligible for Automatic.
class ReadingModel {
  ReadingModel(Json v)
    : id = v['id'] as String,
      label = v['label'] as String,
      service = v['service'] as String,
      destination = v['destination'] as String,
      billing = v['billing'] as String? ?? 'local',
      ready = (v['status'] ?? 'ready') == 'ready',
      tasks = (v['tasks'] as List).cast<String>();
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
    if (!id.startsWith('account:') || id.length <= 8) return false;
    return destination == 'openrouter' && billing == 'personal-credits' ||
        destination == 'openai' &&
            billing == 'chatgpt-plan' &&
            task == 'explain';
  }

  bool get asDefault => server && readingTasks.keys.every(supports);
  bool get usable => readingTasks.keys.any(supports);
}

class ModelSettings {
  ModelSettings(Json value)
    : pairing = value['pairingAvailable'] == true,
      trials = value['planTrialAvailable'] == true,
      companionPractice = value['companionPractice'] == true,
      revision = value['revision'] as int? ?? 0,
      settings = value['settings'] as Json? ?? const {},
      models = items(value, 'models').map(ReadingModel.new).toList(),
      automatic = value['automaticModelId'] as String?,
      reviews = items(value, 'reviews'),
      usage = value['usage'] as Json?,
      recent = items(value, 'recent'),
      localState = value['localState'] as String? ?? 'unconfigured';
  final bool companionPractice, pairing, trials;
  final int revision;
  final Json settings;
  final List<ReadingModel> models;
  final String? automatic;
  final String localState;
  final List<Json> reviews, recent;
  final Json? usage;
  bool get freeOnly => settings['openRouterFreeOnly'] != false;
  String? get freeModel => settings['openRouterFreeModel'] as String?;
  bool get accepted => settings['openRouterFreeAcceptedAt'] is int;
  String get defaultModel => settings['defaultModel'] as String? ?? 'auto';
  String? get autoId => automatic ?? models.firstOrNull?.id;
  bool get rankFavorites => settings['rankFavorites'] == true;
  List<String> get favorites =>
      (settings['favorites'] as List? ?? const []).cast<String>();
  Map<String, String> get tasks =>
      (settings['tasks'] as Json? ?? const <String, dynamic>{})
          .cast<String, String>();
  ReadingModel? find(String? id) => models.where((m) => m.id == id).firstOrNull;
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
      (m) => task == null ? m.asDefault : m.supports(task),
    );
    return [
      if (task != null) 'inherit',
      'source',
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
