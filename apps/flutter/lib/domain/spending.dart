import '../data/api.dart';

/// Server amounts are integer millionths. No rounding on display or write.
String spendText(int amount, [String currency = 'USD']) {
  final whole = amount ~/ 1000000;
  final fraction = (amount % 1000000)
      .toString()
      .padLeft(6, '0')
      .replaceFirst(RegExp(r'0+$'), '');
  final digits = fraction.isEmpty
      ? '$whole'
      : '$whole.${fraction.padRight(2, '0')}';
  return currency == 'USD' ? '\$$digits' : '$digits $currency';
}

class SpendBounds {
  const SpendBounds(this.request, this.day);
  final int request, day;
  bool get valid =>
      request > 0 && request <= day && request <= 1000000 && day <= 10000000;
  List<int> get requests =>
      {10000, 20000, 50000, 100000, request}.toList()..sort();
  List<int> get days => {100000, 200000, 500000, 1000000, day}.toList()..sort();
}

class ProviderTerms {
  ProviderTerms(String provider, Json value)
    : id = provider,
      label = value['label'] as String,
      recipients = (value['recipients'] as List).cast<String>(),
      handling = value['dataHandling'] as String,
      cost = value['cost'] as String,
      currency = value['currency'] as String? ?? 'USD',
      metered = value['metered'] as bool? ?? true,
      keys = Uri.parse(value['keysPage'] as String),
      limits = Uri.tryParse(value['limitsPage'] as String? ?? '') {
    final given = value['consent'] as Json?;
    final defaults = value['defaults'] as Json?;
    revision = given == null ? null : given['revision'] as int;
    bounds = given != null && metered
        ? SpendBounds(given['perTask'] as int, given['daily'] as int)
        : SpendBounds(
            defaults?['perTask'] as int? ?? 20000,
            defaults?['daily'] as int? ?? 200000,
          );
    if (value['provider'] != id ||
        given != null && given['provider'] != id ||
        recipients.isEmpty ||
        !{'openrouter', 'openai'}.contains(id) ||
        metered != (id == 'openrouter') ||
        (metered && !bounds.valid)) {
      throw const ApiFailure(502, 'invalid_consent_terms');
    }
  }
  final String id, label, handling, cost, currency;
  final Uri keys;
  final Uri? limits;
  final List<String> recipients;
  final bool metered;
  late final int? revision;
  late final SpendBounds bounds;
  bool get given => revision != null;
  String get company => label.replaceFirst(RegExp(' API\$'), '');
  String get summary => !given
      ? 'WordPerch sends nothing with this key until you allow it.'
      : !metered
      ? 'Set a spending limit on your $label account.'
      : 'Up to ${spendText(bounds.request, currency)} a request, ${spendText(bounds.day, currency)} a day.';
  bool changed(SpendBounds next) =>
      (!metered || next.valid) &&
      (!given ||
          metered &&
              (bounds.request != next.request || bounds.day != next.day));
  Json change(SpendBounds next) {
    if (!changed(next)) {
      throw const ApiFailure(400, 'intelligence_spend_invalid');
    }
    return {
      'revision': revision,
      if (metered) ...{'perTask': next.request, 'daily': next.day},
    };
  }
}
