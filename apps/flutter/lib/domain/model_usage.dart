import '../data/api.dart';
import '../data/discovery.dart' show items;
import 'reading_models.dart';

String groupedCount(int n) => n.toString().replaceAllMapped(
  RegExp(r'(\d)(?=(\d{3})+$)'),
  (m) => '${m[1]},',
);

/// Receipt amounts are integer millionths. Even the smallest positive
/// reported cost must never appear as a zero charge.
String receiptMoney(int amount, String unit) {
  final symbol = const {
    'USD': r'$',
    'EUR': '€',
    'GBP': '£',
  }[unit.toUpperCase()];
  String label(String value) =>
      symbol == null ? '$value ${unit.toLowerCase()}' : '$symbol$value';
  if (amount > 0 && amount < 50) return 'less than ${label('0.0001')}';
  final tiny = amount > 0 && amount < 10000;
  final divisor = tiny ? 100 : 10000, scale = tiny ? 10000 : 100;
  final rounded = (amount + divisor ~/ 2) ~/ divisor;
  return label(
    '${groupedCount(rounded ~/ scale)}.${(rounded % scale).toString().padLeft(tiny ? 4 : 2, '0')}',
  );
}

class ModelReceipt {
  ModelReceipt(Json row)
    : id = row['id'] as String,
      task = row['task'] as String,
      model = row['model'] as String,
      destination = row['destination'] as String,
      state = row['state'] as String,
      time = row['time'] as int,
      provider = row['provider'] as String?,
      charge = row['charge'] as String? ?? 'none',
      input = row['inputTokens'] as int?,
      output = row['outputTokens'] as int?,
      cost = row['cost'] as int?,
      currency = row['currency'] as String?,
      resolution = row['resolution'] as String?,
      requestedModel = row['requestedModel'] as String?,
      compares = row['compares'] as String?;
  final String id, task, model, destination, state, charge;
  final int time;
  final int? input, output, cost;
  final String? provider, currency, resolution, compares, requestedModel;
  bool get uncertain =>
      state == 'unknown' && charge != 'none' && resolution == null;
  bool get review =>
      destination == 'openai' && state == 'unknown' && resolution == null;
  String get planTime =>
      '${DateTime.fromMillisecondsSinceEpoch(time * 1000, isUtc: true).toString().substring(0, 16)} UTC';
  String get taskName =>
      readingTasks[task] ??
      switch (task) {
        'study_prompt' => 'Study question',
        'chapter_summary' => 'Chapter summary',
        'conversation' => 'Voice conversation',
        _ => 'Reading',
      };
  String get providerLabel => switch (provider) {
    'claude' => 'Claude',
    'chatgpt' || 'openai' => 'ChatGPT',
    'openrouter' => 'OpenRouter',
    'antigravity' => 'Antigravity',
    'ollama' => 'Ollama',
    null || '' => switch (destination) {
      'openai' => 'ChatGPT plan',
      'local' => 'On this server',
      'notes-sample' || 'companion-practice' => 'Practice',
      _ => 'Unverified',
    },
    final String p => p[0].toUpperCase() + p.substring(1),
  };
  String get outcome => switch (state) {
    'completed' => 'Completed',
    'started' => 'In progress',
    'cancelled' => 'Cancelled',
    'sources' => 'Sources only',
    'unknown' => 'Outcome unknown',
    'failed' => 'Failed',
    'refused' => 'Not sent',
    _ => 'Incomplete',
  };
  String get payment {
    if (resolution == 'not_charged') return 'You marked this not charged';
    if (state == 'refused') return 'Not charged';
    if (charge == 'none') {
      return destination == 'local' ? 'No charge' : 'No charge (practice)';
    }
    if (charge == 'allowance') {
      return state == 'unknown'
          ? 'Plan allowance, not confirmed'
          : 'Plan allowance';
    }
    if (cost != null && currency != null) {
      final value = receiptMoney(cost!, currency!);
      if (charge == 'estimate') return 'About $value (estimate)';
      if (charge == 'confirmed') return value;
    }
    return 'Cost unknown';
  }

  String? get tokens => input == null && output == null
      ? null
      : [
          if (input != null) '${groupedCount(input!)} in',
          if (output != null) '${groupedCount(output!)} out',
        ].join(', ');

  String line(bool mixed) => {
    if (mixed || provider != null) providerLabel,
    model,
    ?tokens,
    if (charge != 'none' || state == 'refused' || resolution != null) payment,
    outcome,
  }.join(' · ');
  String? comparison(List<ModelReceipt> all) {
    if (compares != null) {
      final original = all.where((r) => r.id == compares).firstOrNull;
      return original == null
          ? 'Compared with an earlier answer'
          : 'Compared with the answer from ${original.model}';
    }
    final next = all.where((r) => r.compares == id).firstOrNull;
    return next == null ? null : 'Compared with ${next.model}';
  }
}

class UsageSummary {
  UsageSummary(Json v)
    : day = v['day'] as int? ?? 0,
      month = v['month'] as int? ?? 0,
      daily = v['limits']?['daily'] as int?,
      monthly = v['limits']?['monthly'] as int?,
      unpriced = v['unpriced'] as int? ?? 0,
      spend = items(v, 'spend'),
      costs = items(v, 'costs');
  final int day, month, unpriced;
  final int? daily, monthly;
  final List<Json> spend, costs;
  String get reported => [
    for (final row in costs)
      '${row['estimated'] == true ? 'About ' : ''}${receiptMoney(row['amount'] as int, row['currency'] as String)}',
  ].join(', ');
  String? get limitNote {
    final windows = [(day, daily, '24 hours'), (month, monthly, '30 days')];
    for (final (n, limit, period) in windows) {
      if (limit != null && n >= limit) {
        return 'You’ve used $limit AI requests in the last $period. Your books, notes and sources still work.';
      }
    }
    for (final v in spend) {
      final used = v['spent'] as int,
          request = v['perTask'] as int,
          limit = v['daily'] as int;
      if (used + request > limit) {
        return 'Another request could exceed your daily spending limit.';
      }
      if (used * 10 >= limit * 8) {
        return 'You’re close to your daily spending limit.';
      }
    }
    final sorted = windows.where((v) => v.$2 != null).toList()
      ..sort((a, b) => (b.$1 / b.$2!).compareTo(a.$1 / a.$2!));
    for (final (n, limit, period) in sorted) {
      if (n * 10 >= limit! * 8) {
        return 'You’ve used $n of $limit AI requests for the last $period.';
      }
    }
    return null;
  }
}
