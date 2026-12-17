import 'api.dart';
import '../domain/spending.dart';
export '../domain/spending.dart';

class Spending {
  const Spending(this.api, this.reader);
  final Api api;
  final String reader;
  Map<String, String> _path(String id) {
    if (api.isDisplay || !const {'openrouter', 'openai'}.contains(id)) {
      throw const ApiFailure(403, 'reader_consent_unavailable');
    }
    return {'provider': id};
  }

  Future<ProviderTerms> read(String id) async => ProviderTerms(
    id,
    await api.get(Operation.getAiConsent, reader: reader, path: _path(id)),
  );
  Future<void> allow(ProviderTerms terms, SpendBounds bounds) async {
    final response = (await api.call(
      Operation.allowAiProvider,
      reader: reader,
      path: _path(terms.id),
      body: terms.change(bounds),
    )).object;
    if (response['provider'] != terms.id || response['revision'] is! int) {
      throw const ApiFailure(502, 'invalid_consent_response');
    }
  }

  Future<void> withdraw(ProviderTerms terms) async {
    if (!terms.given) return;
    await api.call(
      Operation.withdrawAiProvider,
      reader: reader,
      path: _path(terms.id),
    );
  }
}
