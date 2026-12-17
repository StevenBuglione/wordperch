import '../data/api.dart';
import '../data/api/models.g.dart' as wire;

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
  ProviderTerms(String provider, wire.ConsentTerms value)
    : id = provider,
      label = value.label,
      recipients = value.recipients,
      handling = value.dataHandling,
      cost = value.cost,
      currency = value.currency ?? 'USD',
      metered = value.metered ?? true,
      keys = Uri.parse(value.keysPage),
      limits = Uri.tryParse(value.limitsPage ?? '') {
    final given = value.consent;
    final defaults = value.defaults;
    revision = given?.revision;
    bounds = given != null && metered
        ? SpendBounds(given.perTask ?? 0, given.daily ?? 0)
        : SpendBounds(defaults?.perTask ?? 20000, defaults?.daily ?? 200000);
    if (value.provider != id ||
        given != null && given.provider != id ||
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
  wire.ConsentChange change(SpendBounds next) {
    if (!changed(next)) {
      throw const ApiFailure(400, 'intelligence_spend_invalid');
    }
    return metered
        ? wire.ConsentChange(
            revision: revision,
            perTask: next.request,
            daily: next.day,
          )
        : wire.ConsentChange(revision: revision);
  }
}
