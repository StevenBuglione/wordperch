import '../domain/spending.dart';
import 'api.dart';
import 'api/calls.g.dart';

export '../domain/spending.dart';

class Spending {
  const Spending(this.api, this.reader);
  final Api api;
  final String reader;
  String _provider(String id) {
    if (api.isDisplay || !const {'openrouter', 'openai'}.contains(id)) {
      throw const ApiFailure(403, 'reader_consent_unavailable');
    }
    return id;
  }

  Future<ProviderTerms> read(String id) async => ProviderTerms(
    id,
    await ApiCalls(api).getAiConsent(provider: _provider(id), reader: reader),
  );
  Future<void> allow(ProviderTerms terms, SpendBounds bounds) async {
    final response = await ApiCalls(api).allowAiProvider(
      provider: _provider(terms.id),
      reader: reader,
      body: terms.change(bounds),
    );
    if (response.provider != terms.id) {
      throw const ApiFailure(502, 'invalid_consent_response');
    }
  }

  Future<void> withdraw(ProviderTerms terms) async {
    if (!terms.given) return;
    await ApiCalls(
      api,
    ).withdrawAiProvider(provider: _provider(terms.id), reader: reader);
  }
}
