import 'reading_models.dart';

enum Priority {
  balanced('Balanced'),
  fast('Fast'),
  quality('Quality');

  const Priority(this.title);
  final String title;
}

typedef Advice = ({ReadingModel model, int useful, int cold, int warm});

/// Same reviewed Explain pack as shared/core/study/ModelReview.kt. Comparing
/// unlike cohorts, stale models or ambiguous scores would mislead the reader.
Map<Priority, Advice> suggestions(ModelSettings state) {
  final rows = state.reviews.where((r) => r['task'] == 'explain').toList();
  if (rows.length < 2 || rows.length > 8) return {};
  final cohort = rows.first['cohort'];
  if (cohort is! String || !RegExp(r'^[a-f0-9]{64}$').hasMatch(cohort)) {
    return {};
  }
  final options = <String, Advice>{};
  for (final row in rows) {
    final id = row['modelId'],
        useful = row['useful'],
        cold = row['coldP95Ms'],
        warm = row['warmP95Ms'];
    if (row['pack'] != 'explain-v1' ||
        row['cohort'] != cohort ||
        row['answerable'] != 17 ||
        row['abstained'] != 7 ||
        useful is! int ||
        useful < 16 ||
        useful > 17 ||
        cold is! int ||
        cold <= 0 ||
        warm is! int ||
        warm <= 0 ||
        id is! String ||
        options.containsKey(id)) {
      return {};
    }
    final matches = state.models.where((m) => m.id == id);
    if (matches.length != 1 ||
        !matches.single.server ||
        !matches.single.supports('explain')) {
      return {};
    }
    options[id] = (
      model: matches.single,
      useful: useful,
      cold: cold,
      warm: warm,
    );
  }
  final values = options.values;
  final best = values.map((v) => v.useful).reduce((a, b) => a > b ? a : b);
  final fastest = values.map((v) => v.warm).reduce((a, b) => a < b ? a : b);
  final result = <Priority, Advice>{};
  for (final priority in Priority.values) {
    num merit(Advice v) => switch (priority) {
      Priority.balanced => v.useful / best + fastest / v.warm,
      Priority.fast => -v.warm,
      Priority.quality => v.useful,
    };
    final top = values.map(merit).reduce((a, b) => a > b ? a : b);
    final tied = values.where((v) => merit(v) == top);
    if (tied.length == 1) result[priority] = tied.single;
  }
  return result;
}
