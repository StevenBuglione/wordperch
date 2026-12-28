import '../data/api/models.g.dart' as wire;

String groupedCount(int n) => n.toString().replaceAllMapped(
  RegExp(r'(\d)(?=(\d{3})+$)'),
  (m) => '${m[1]},',
);

String _priced(String value, String unit) {
  final symbol = const {
    'USD': r'$',
    'EUR': '€',
    'GBP': '£',
  }[unit.toUpperCase()];
  return symbol == null ? '$value ${unit.toLowerCase()}' : '$symbol$value';
}

String? leastMoney(int amount, String unit) =>
    amount > 0 && amount < 50 ? _priced('0.0001', unit) : null;

String receiptMoney(int amount, String unit) {
  final tiny = amount > 0 && amount < 10000;
  final divisor = tiny ? 100 : 10000, scale = tiny ? 10000 : 100;
  final rounded = (amount + divisor ~/ 2) ~/ divisor;
  return _priced(
    '${groupedCount(rounded ~/ scale)}.${(rounded % scale).toString().padLeft(tiny ? 4 : 2, '0')}',
    unit,
  );
}

class ModelReceipt {
  ModelReceipt(wire.ModelReceipt row)
    : id = row.id,
      task = row.task,
      model = row.model,
      destination = row.destination,
      state = row.state,
      time = row.time,
      provider = row.provider,
      charge = row.charge?.wire ?? 'none',
      input = row.inputTokens,
      output = row.outputTokens,
      cost = row.cost,
      currency = row.currency,
      resolution = row.resolution?.wire,
      requestedModel = row.requestedModel,
      compares = row.compares,
      aloud = row.aloud;
  final String id, task, model, destination, state, charge;
  final int time;
  final int? input, output, cost;
  final String? provider, currency, resolution, compares, requestedModel;
  final wire.ReadAloudReceipt? aloud;
  int get last => aloud?.until ?? time;
  bool get uncertain =>
      state == 'unknown' && charge != 'none' && resolution == null;
  bool get review =>
      destination == 'openai' && state == 'unknown' && resolution == null;
  DateTime get planTime =>
      DateTime.fromMillisecondsSinceEpoch(time * 1000, isUtc: true);
  String? get providerName => switch (provider) {
    'claude' => 'Claude',
    'chatgpt' || 'openai' => 'ChatGPT',
    'openrouter' => 'OpenRouter',
    'antigravity' => 'Antigravity',
    null || '' => null,
    final String p when p.contains(RegExp('[.:]')) => p,
    final String p => p[0].toUpperCase() + p.substring(1),
  };
}

enum UsageLimit {
  daySpent,
  monthSpent,
  moneyOver,
  moneyClose,
  dayNear,
  monthNear,
}

typedef ReachedLimit = ({UsageLimit kind, int used, int most});

class UsageSummary {
  UsageSummary(wire.UsageSummary v)
    : day = v.day ?? 0,
      month = v.month ?? 0,
      daily = v.limits?.daily,
      monthly = v.limits?.monthly,
      unpriced = v.unpriced ?? 0,
      spend = v.spend ?? const [],
      costs = v.costs ?? const [];
  final int day, month, unpriced;
  final int? daily, monthly;
  final List<wire.UsageSpend> spend;
  final List<wire.UsageSummaryCostsItem> costs;
  Iterable<wire.UsageSummaryCostsItem> get paidCosts =>
      costs.where((row) => row.amount > 0);

  ReachedLimit? get limit {
    final windows = [
      (day, daily, UsageLimit.daySpent, UsageLimit.dayNear),
      (month, monthly, UsageLimit.monthSpent, UsageLimit.monthNear),
    ];
    for (final (used, most, spent, _) in windows) {
      if (most != null && used >= most) {
        return (kind: spent, used: used, most: most);
      }
    }
    for (final v in spend) {
      if (v.spent + v.perTask > v.daily) {
        return (kind: UsageLimit.moneyOver, used: v.spent, most: v.daily);
      }
      if (v.spent * 10 >= v.daily * 8) {
        return (kind: UsageLimit.moneyClose, used: v.spent, most: v.daily);
      }
    }
    final sorted = windows.where((v) => v.$2 != null).toList()
      ..sort((a, b) => (b.$1 / b.$2!).compareTo(a.$1 / a.$2!));
    for (final (used, most, _, near) in sorted) {
      if (used * 10 >= most! * 8) return (kind: near, used: used, most: most);
    }
    return null;
  }
}
